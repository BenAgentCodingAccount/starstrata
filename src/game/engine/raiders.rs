//! Bringing raiders in from the debug key, until ships bring them.

use super::GameEngine;
use crate::game::ai::raiders::{places_round, spawn_raider, RAIDER_FACTION};
use crate::game::world::Position;

/// How many raiders the debug key brings.
const RAIDERS: usize = 3;
/// How far from the player's people they turn up, in tiles.
const AWAY: (u16, u16) = (8, 14);

impl GameEngine {
    /// Debug: bring [`RAIDERS`] armed raiders of [`RAIDER_FACTION`] onto
    /// the level of the possessed person (else the first of the player's
    /// people), between 8 and 14 tiles from them. Between ticks, like
    /// setting a scene. Returns how many came.
    pub fn debug_spawn_raiders(&mut self) -> usize {
        let near = self.player().or_else(|| self.first_person());
        let Some(near) = near.and_then(|who| self.ecs.get::<Position>(who).copied()) else {
            return 0;
        };
        let places = places_round(self.grids(), self.defs(), near, AWAY, RAIDERS);
        for &at in &places {
            spawn_raider(&mut self.ecs, at, RAIDER_FACTION);
        }
        places.len()
    }
}
