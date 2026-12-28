//! What a hull sensor or a sensor console is doing, for those who look.

use bevy_ecs::world::World;

use super::{hearing, Hearing, NO_POWER};
use crate::game::grid::Grids;
use crate::game::sector::{IntelLevel, SectorMap};
use crate::game::workplace::{faced, level_of, workers};
use crate::game::world::{Position, TileKind};

impl crate::game::GameEngine {
    /// Whether someone could work at the sensor console at `at` now.
    pub fn console_is_ready(&self, at: Position) -> bool {
        super::is_ready(self.grids(), at)
    }

    /// Whether there is a sensor console of the player's at `at`, with power
    /// or without.
    pub fn is_players_console(&self, at: Position) -> bool {
        let ours = self.grids().get(at.grid);
        ours.is_some_and(|g| g.owner.is_player())
            && level_of(self.grids(), at)
                .is_some_and(|l| l.tile_map.tile(at.x, at.y) == Some(TileKind::SensorConsole))
    }

    /// The player's sensor console the possessed person faces.
    pub fn faced_console(&self) -> Option<Position> {
        let who = self.player()?;
        let at = faced(&self.ecs, self.grids(), who, TileKind::SensorConsole)?;
        self.is_players_console(at).then_some(at)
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
        let map = world.resource::<SectorMap>();
        let mut left = map.sites.iter().filter(|s| s.intel < IntelLevel::RoughType);
        left.any(|s| hearing(world, map, grids, s) != Hearing::Nothing)
    };
    Some(match kind {
        TileKind::ActiveRadar if radar.wait > 0 => {
            format!("Cooling down: {} s", radar.wait.div_ceil(10))
        }
        TileKind::ActiveRadar => "Ready to ping".to_string(),
        TileKind::SensorConsole if !workers(world, at).is_empty() => "Manned".to_string(),
        TileKind::SensorConsole => "Nobody at it".to_string(),
        _ if busy() => "It hears something".to_string(),
        _ => "Listening".to_string(),
    })
}
