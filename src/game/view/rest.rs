//! Read-only view of lying down ([`crate::game::medical::lying`]).

use bevy_ecs::entity::Entity;

use crate::game::engine::GameEngine;
use crate::game::world::PlayerCommand;

impl GameEngine {
    /// Whether `who` lies down by choice (not because they are down).
    pub fn resting(&self, who: Entity) -> bool {
        self.ecs.get::<crate::game::medical::Lying>(who).is_some()
    }

    /// The command that lies the player down, or gets them up when they
    /// lie by choice.
    pub fn rest_toggle(&self) -> PlayerCommand {
        let down = !self.player().is_some_and(|p| self.resting(p));
        PlayerCommand::Rest { down }
    }
}
