//! Read-only view of which way laser turrets aim ([`crate::game::turrets`]).

use crate::game::engine::GameEngine;
use crate::game::guns::path::Point;
use crate::game::turrets::aims_at;
use crate::game::world::{Position, TileKind};

/// A turret that has power, and what it aims at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TurretAim {
    /// The turret's tile.
    pub at: Position,
    /// The way to its target, in its grid's tile space (1/65536 tiles);
    /// `None` with nobody to aim at.
    pub way: Option<Point>,
}

impl GameEngine {
    /// The turrets that have power, by grid, level and `(y, x)`, and whom
    /// each would shoot now, were it cool.
    pub fn turret_aims(&self) -> Vec<TurretAim> {
        let grids = self.grids();
        let mut found: Vec<Position> = Vec::new();
        for grid in grids.iter() {
            for (z, level) in grid.levels.iter() {
                let powered = level.power.powered.iter();
                let turrets = powered
                    .filter(|&&(x, y)| level.tile_map.tile(x, y) == Some(TileKind::LaserTurret));
                found.extend(turrets.map(|&(x, y)| Position::new(grid.id, x, y, z)));
            }
        }
        found.sort_unstable_by_key(|at| (at.grid, at.z, at.y, at.x));
        let aim = |at| TurretAim {
            at,
            way: aims_at(&self.ecs, grids, at),
        };
        found.into_iter().map(aim).collect()
    }
}
