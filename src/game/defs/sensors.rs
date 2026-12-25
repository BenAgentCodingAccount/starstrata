//! What hull sensors do (`sensors.ron`, [`crate::game::sensors`]).

use serde::{Deserialize, Serialize};

use super::Defs;
use crate::game::sector::SiteSignature;
use crate::game::world::TileKind;

/// One kind of hull sensor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SensorDef {
    pub kind: TileKind,
    /// How far it sees at full strength, in map units.
    pub range: u32,
    /// How far it sees at all.
    pub reach: u32,
    /// Percent of a site's heat it picks up.
    #[serde(default)]
    pub thermal_gain: u32,
    /// Of its radio.
    #[serde(default)]
    pub em_gain: u32,
    /// Of its radar echo.
    #[serde(default)]
    pub rcs_gain: u32,
    /// The least it gets of any site in reach.
    pub least: u32,
    /// How many ticks before raiders arrive it sees them coming.
    #[serde(default)]
    pub raid_warning: u32,
    /// How much a ping gives it away.
    #[serde(default)]
    pub emission: u32,
    /// An active sensor's ping; `None` for one that only listens.
    #[serde(default)]
    pub ping: Option<PingDef>,
}

/// What a ping takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PingDef {
    /// Ticks until the next.
    pub cooldown_ticks: u32,
    /// Power on top of its draw, for a tick.
    pub power_spike: u32,
}

/// `sensors.ron`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SensorsDef {
    pub sensors: Vec<SensorDef>,
    pub shift_ticks: u64,
    pub practice_ticks: u64,
}

impl SensorDef {
    /// What it gets of a site that looks like `signature`, `distance` map
    /// units off: 0 out of reach.
    pub fn strength(&self, signature: SiteSignature, distance: u32) -> u32 {
        if distance > self.reach {
            return 0;
        }
        let heard = u32::from(signature.thermal) * self.thermal_gain
            + u32::from(signature.em) * self.em_gain
            + u32::from(signature.radar_rcs) * self.rcs_gain;
        (heard / 100).max(self.least) * self.range / distance.max(self.range)
    }
}

impl SensorsDef {
    /// What the tile `kind` does, if it is a hull sensor.
    pub fn of(&self, kind: TileKind) -> Option<&SensorDef> {
        self.sensors.iter().find(|s| s.kind == kind)
    }

    /// The ping of the active radar.
    pub fn ping(&self) -> Option<PingDef> {
        self.sensors.iter().find_map(|s| s.ping)
    }
}

impl Defs {
    /// `sensors.ron`: each hull sensor there once, with some range, a
    /// strength for every site and a ping only for the active radar.
    pub(super) fn validate_sensors(&self) -> Result<(), String> {
        let def = &self.sensors;
        let kinds = TileKind::ALL.into_iter().filter(|k| k.is_hull_sensor());
        let once = |kind| def.sensors.iter().filter(|s| s.kind == kind).count() == 1;
        let works = |s: &SensorDef| {
            let gains = [s.thermal_gain, s.em_gain, s.rcs_gain];
            s.kind.is_hull_sensor()
                && s.range > 0
                && s.reach >= s.range
                && s.least > 0
                && gains.iter().chain([&s.least]).all(|&g| g <= 1000)
                && s.ping.is_some() == (s.kind == TileKind::ActiveRadar)
        };
        let all = kinds.into_iter().all(once) && def.sensors.iter().all(works);
        if all && def.shift_ticks > 0 && def.practice_ticks > 0 {
            return Ok(());
        }
        Err(
            "sensors.ron: each hull sensor once, with a range, a reach no shorter and a \
             least above 0, a ping for the active radar alone, and ticks above 0"
                .to_string(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defs() -> &'static SensorsDef {
        &Defs::builtin().sensors
    }

    #[test]
    fn each_sensor_is_best_at_what_it_looks_for() {
        let of = |kind| *defs().of(kind).unwrap();
        let [eye, ear, dish] = [
            of(TileKind::Telescope),
            of(TileKind::PassiveRadar),
            of(TileKind::ActiveRadar),
        ];
        let hot = SiteSignature {
            thermal: 700,
            em: 50,
            radar_rcs: 100,
        };
        let loud = SiteSignature {
            thermal: 50,
            em: 700,
            radar_rcs: 100,
        };
        let dark = SiteSignature {
            thermal: 50,
            em: 50,
            radar_rcs: 700,
        };
        assert!(eye.strength(hot, 10) > 2 * ear.strength(hot, 10));
        assert!(ear.strength(loud, 10) > 2 * eye.strength(loud, 10));
        // Ticks to scan a dark hulk whole: far fewer with the dish.
        let cooldown = dish.ping.unwrap().cooldown_ticks;
        let pinged = 1000_u32.div_ceil(dish.strength(dark, 10)) * cooldown;
        for listener in [eye, ear] {
            assert!(pinged * 3 < 1_000_000 / listener.strength(dark, 10));
        }
    }

    #[test]
    fn strength_falls_with_distance_to_nothing_out_of_reach() {
        let eye = defs().of(TileKind::Telescope).unwrap();
        let hot = SiteSignature {
            thermal: 700,
            em: 0,
            radar_rcs: 0,
        };
        let at = |d| eye.strength(hot, d);
        assert_eq!(at(0), at(eye.range));
        assert_eq!(at(2 * eye.range), at(0) / 2);
        assert!(at(eye.reach) > 0);
        assert_eq!(at(eye.reach + 1), 0);
        // About three minutes for one it is good at.
        assert!((1500..2100).contains(&(1_000_000 / at(10))));
    }
}
