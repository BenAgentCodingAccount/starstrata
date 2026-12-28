//! What hull sensors do (`sensors.ron`, [`crate::game::sensors`]).

use serde::{Deserialize, Serialize};

use super::Defs;
use crate::game::sector::SiteSignature;
use crate::game::world::TileKind;

/// One kind of hull sensor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SensorDef {
    pub kind: TileKind,
    /// Percent of a site's heat it picks up by listening.
    #[serde(default)]
    pub thermal_gain: u32,
    /// Of its radio.
    #[serde(default)]
    pub em_gain: u32,
    /// How many ticks before raiders arrive it sees them coming.
    #[serde(default)]
    pub raid_warning: u32,
    /// An active sensor's ping; `None` for one that only listens.
    #[serde(default)]
    pub ping: Option<PingDef>,
}

/// What a ping takes, and gets.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PingDef {
    /// Ticks until the next.
    pub cooldown_ticks: u32,
    /// Power on top of its draw, for a tick.
    pub power_spike: u32,
    /// How narrow and how wide its cone can be, in degrees.
    pub widths: (u16, u16),
    /// How far the narrowest goes, in map units.
    pub reach: u32,
    /// The points of scan progress the narrowest gets of something near.
    pub clarity: u32,
    /// How much one gives the player away to whoever is in it.
    pub emission: u32,
}

/// `sensors.ron`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SensorsDef {
    pub sensors: Vec<SensorDef>,
    /// Within this many map units a site is as loud as it gets.
    pub near: u32,
    /// The least a site must be to be heard at all, fainter with distance.
    pub quietest: u32,
    /// How fast listening goes.
    pub rate: u32,
    /// How much better a ping is, and how much earlier attacks are seen,
    /// with someone at a console, in percent on top of their skill.
    pub manned_percent: u32,
    pub shift_ticks: u64,
    pub practice_ticks: u64,
}

impl PingDef {
    /// The power there is in a cone `width` degrees wide against the
    /// narrowest: `most` for that, and less the wider, as the root.
    fn thinned(&self, most: u32, width: u16) -> u32 {
        let most = u64::from(most);
        let width = u64::from(width.max(self.widths.0));
        (most * most * u64::from(self.widths.0) / width).isqrt() as u32
    }

    /// How far a ping `width` degrees wide goes, in map units.
    pub fn reach_of(&self, width: u16) -> u32 {
        self.thinned(self.reach, width)
    }

    /// The points of scan progress it gets of a site `distance` off that
    /// looks like `signature`: more the narrower it is, the nearer the site,
    /// and the more that throws back. 0 out of reach.
    pub fn points(&self, signature: SiteSignature, distance: u32, width: u16) -> u32 {
        let reach = self.reach_of(width).max(1);
        if distance > reach {
            return 0;
        }
        let echo = (u32::from(signature.radar_rcs) + 300).min(1200);
        let near = 1000 - 750 * distance / reach;
        self.thinned(self.clarity, width) * echo / 1000 * near / 1000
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

    /// What `sensor` hears of a site `distance` map units off that looks
    /// like `signature`, each time it listens, in thousandths of a point of
    /// scan progress: 0 for one too quiet for how far it is.
    pub fn heard(&self, sensor: &SensorDef, signature: SiteSignature, distance: u32) -> u32 {
        let loud = u32::from(signature.thermal) * sensor.thermal_gain
            + u32::from(signature.em) * sensor.em_gain;
        let loud = loud / 100 * self.near / distance.max(self.near);
        if loud < self.quietest {
            return 0;
        }
        (loud * self.rate).isqrt()
    }
}

impl Defs {
    /// `sensors.ron`: each hull sensor there once, one that listens hearing
    /// something and the active radar alone with a ping.
    pub(super) fn validate_sensors(&self) -> Result<(), String> {
        let def = &self.sensors;
        let kinds = TileKind::ALL.into_iter().filter(|k| k.is_hull_sensor());
        let once = |kind| def.sensors.iter().filter(|s| s.kind == kind).count() == 1;
        let ping_works = |p: PingDef| {
            let (least, most) = p.widths;
            (1..=most).contains(&least)
                && most <= 180
                && (1..=100_000).contains(&p.reach)
                && (1..=10_000).contains(&p.clarity)
        };
        let works = |s: &SensorDef| {
            let gain = s.thermal_gain + s.em_gain;
            let active = s.kind == TileKind::ActiveRadar;
            s.kind.is_hull_sensor()
                && gain <= 1000
                && (active || gain > 0)
                && s.ping.is_some() == active
                && s.ping.is_none_or(ping_works)
        };
        let all = kinds.into_iter().all(once) && def.sensors.iter().all(works);
        let above = [def.near, def.quietest, def.rate]
            .iter()
            .all(|&n| (1..=10_000).contains(&n));
        if all && above && def.shift_ticks > 0 && def.practice_ticks > 0 {
            return Ok(());
        }
        Err(
            "sensors.ron: each hull sensor once, one that listens with a gain, a ping for the \
             active radar alone, its widths from 1 to 180 degrees, and the rest above 0"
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

    const HOT: SiteSignature = SiteSignature {
        thermal: 700,
        em: 50,
        radar_rcs: 700,
    };
    const COLD: SiteSignature = SiteSignature {
        thermal: 0,
        em: 0,
        radar_rcs: 700,
    };

    #[test]
    fn listening_gets_less_the_farther_and_nothing_of_the_cold() {
        let eye = defs().of(TileKind::Telescope).unwrap();
        let ear = defs().of(TileKind::PassiveRadar).unwrap();
        let at = |d| defs().heard(eye, HOT, d);
        assert_eq!(at(0), at(defs().near));
        assert!(at(30) > 2 * defs().heard(ear, HOT, 30));
        assert!(at(500) < at(100) && at(500) > 0);
        assert!(at(2600) > 0, "a loud one by the next planet");
        assert_eq!(at(8000), 0, "too far");
        assert_eq!(defs().heard(eye, COLD, 1), 0);
        assert_eq!(defs().heard(ear, COLD, 1), 0);
    }

    #[test]
    fn a_narrow_ping_goes_farther_and_tells_more_than_a_wide_one() {
        use crate::game::sector::{sites::ROUGH_AT, SCANNED};
        let ping = defs().ping().unwrap();
        let (narrow, wide) = ping.widths;
        assert!(ping.reach_of(narrow) > 3 * ping.reach_of(wide));
        assert!(ping.points(COLD, 60, narrow) >= SCANNED);
        let vague = ping.points(COLD, 60, wide);
        assert!((200..ROUGH_AT).contains(&vague), "{vague}");
        // Plated against radar, it takes a few more.
        let plated = SiteSignature {
            radar_rcs: 150,
            ..COLD
        };
        assert!((ROUGH_AT..SCANNED).contains(&ping.points(plated, 60, narrow)));
        // As far as the next planet only a narrow one gets.
        assert_eq!(ping.points(COLD, 2600, wide), 0);
        assert!(ping.points(COLD, 2600, narrow) >= ROUGH_AT);
    }
}
