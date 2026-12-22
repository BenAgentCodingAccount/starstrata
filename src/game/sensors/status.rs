//! What a hull sensor or a sensor console is doing, for those who look.

use bevy_ecs::world::World;

use super::{has_work, NO_POWER};
use crate::game::grid::Grids;
use crate::game::sector::SectorMap;
use crate::game::workplace::{level_of, workers};
use crate::game::world::{Position, TileKind};

impl crate::game::GameEngine {
    /// Whether someone could work at the sensor console at `at` now.
    pub fn console_is_ready(&self, at: Position) -> bool {
        super::is_ready(&self.ecs, self.grids(), at)
    }
}

/// In words, what the hull sensor or sensor console at `at` is doing;
/// `None` for anything else.
pub fn status(world: &World, grids: &Grids, at: Position) -> Option<String> {
    let level = level_of(grids, at)?;
    let kind = level.tile_map.tile(at.x, at.y)?;
    if !kind.is_hull_sensor() && kind != TileKind::SensorConsole {
        return None;
    }
    if level.power.powered.binary_search(&at.xy()).is_err() {
        return Some(NO_POWER.to_string());
    }
    let radar = level.radars.get(&at.xy()).copied().unwrap_or_default();
    let busy = || {
        let grid = grids.get(at.grid)?;
        let map = world.resource::<SectorMap>();
        Some(has_work(map, world.resource(), grid))
    };
    Some(match kind {
        TileKind::ActiveRadar if radar.wait > 0 => {
            format!("Cooling down: {} s", radar.wait.div_ceil(10))
        }
        TileKind::ActiveRadar => "Ready to ping".to_string(),
        TileKind::SensorConsole if !workers(world, at).is_empty() => "Manned".to_string(),
        TileKind::SensorConsole => "Nobody at it".to_string(),
        _ if busy() == Some(true) => "Scanning".to_string(),
        _ => "Nothing left to find in reach".to_string(),
    })
}
