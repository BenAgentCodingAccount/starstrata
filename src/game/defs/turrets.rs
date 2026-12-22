//! The definition of the laser turret: its tile's `turret` (`tiles.ron`),
//! and the checks on it.

use serde::{Deserialize, Serialize};

use super::{Defs, ShotDef, MAX_SPREAD};
use crate::game::world::TileKind;

/// How a turret finds and shoots its targets ([`crate::game::turrets`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurretDef {
    /// How far off, in tiles, it picks a target.
    pub range_tiles: u16,
    /// Degrees it covers, half to each side of the way it faces; 360 is all
    /// round.
    pub arc: u16,
    /// Ticks from one shot to the next.
    pub fire_cooldown_ticks: u16,
    /// How far off its aim a shot may go, to either side, in hundredths of
    /// a degree.
    pub spread: u32,
    /// The hull tiles it can be mounted on when it stands outside.
    pub mounts_on: Vec<TileKind>,
    /// What it shoots, as a gun's shot in `items.ron`.
    pub shot: ShotDef,
}

impl TurretDef {
    fn works(&self) -> bool {
        (1..=64).contains(&self.range_tiles)
            && (1..=360).contains(&self.arc)
            && self.fire_cooldown_ticks > 0
            && self.spread <= MAX_SPREAD
            && !self.mounts_on.is_empty()
            && self.shot.speed > 0
            && self.shot.range >= self.range_tiles
    }
}

impl Defs {
    /// How the laser turret works.
    pub fn turret(&self) -> &TurretDef {
        self.tile(TileKind::LaserTurret)
            .turret
            .as_ref()
            .expect("validate_turret: the laser turret's tile has `turret`")
    }

    /// Check the turret's numbers, on its tile and no other.
    pub(super) fn validate_turret(&self) -> Result<(), String> {
        for def in &self.tiles {
            let ok = match &def.turret {
                Some(turret) => def.kind == TileKind::LaserTurret && turret.works(),
                None => def.kind != TileKind::LaserTurret,
            };
            if !ok {
                return Err(format!(
                    "tiles.ron: {}: the laser turret's tile, and no other, needs a turret \
                     with a range its shots reach, an arc, a cooldown and a hull to mount on",
                    def.name
                ));
            }
            let shot = def.turret.iter().map(|t| &t.shot);
            let left = shot.flat_map(|s| [s.drops, s.casing]).flatten();
            for item in left {
                if self.item(item).is_none() {
                    return Err(format!("tiles.ron: {}'s shot leaves item {item}", def.name));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(change: impl FnOnce(&mut TurretDef)) -> Result<(), String> {
        let mut defs = Defs::builtin().clone();
        let tiles = &mut defs.tiles;
        let def = tiles.iter_mut().find_map(|d| d.turret.as_mut()).unwrap();
        change(def);
        defs.validate_turret()
    }

    #[test]
    fn a_turret_must_be_able_to_hit_what_it_picks() {
        assert_eq!(check(|_| {}), Ok(()));
        assert!(check(|t| t.shot.range = t.range_tiles - 1).is_err());
        assert!(check(|t| t.fire_cooldown_ticks = 0).is_err());
        assert!(check(|t| t.arc = 361).is_err());
        assert!(check(|t| t.mounts_on.clear()).is_err());
        assert!(check(|t| t.shot.drops = Some(9999)).is_err());
    }
}
