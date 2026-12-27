//! Read-only view of lying down ([`crate::game::medical::lying`]), sleep and
//! whose bunk is whose ([`crate::game::sleep`]).

use bevy_ecs::entity::Entity;

use crate::game::engine::GameEngine;
use crate::game::sleep::{self, Rest};
use crate::game::world::{PersistId, PlayerCommand, Position};

/// How rested someone is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestView {
    /// In percent.
    pub pct: u8,
    pub asleep: bool,
    pub has_bunk: bool,
    /// Tired enough to mind it.
    pub tired: bool,
}

impl GameEngine {
    /// How rested `who` is; `None` for those who never tire.
    pub fn rest_of(&self, who: Entity) -> Option<RestView> {
        let rest = self.ecs.get::<Rest>(who)?;
        Some(RestView {
            pct: rest.pct(),
            asleep: sleep::is_asleep(&self.ecs, who),
            has_bunk: rest.bunk.is_some(),
            tired: rest.pct() < self.defs().day.rest.tired_below,
        })
    }

    /// Whose the bunk at `at` is (`PersistId`), and `None` within when it is
    /// nobody's. `None` where there is no bunk of the player's.
    pub fn bunk_owner(&self, at: Position) -> Option<Option<u64>> {
        let owner = || sleep::owner_of(&self.ecs, at);
        let id = |who| self.ecs.get::<PersistId>(who).map(|id| id.0);
        sleep::is_bunk(self.grids(), at).then(|| owner().and_then(id))
    }

    /// What the possessed person can do with the bunk at `at`: have it, and
    /// sleep in it when they stand on it.
    pub(super) fn bunk_by_hand(&self, at: Position) -> Vec<(String, PlayerCommand)> {
        let (Some(me), Some(owner)) = (self.player(), self.bunk_owner(at)) else {
            return Vec::new();
        };
        let mut rows = Vec::new();
        if self.player_position() == Some(at) && !self.resting(me) {
            let down = PlayerCommand::Rest { down: true };
            rows.push(("Lie down and sleep".to_string(), down));
        }
        if self.ecs.get::<Rest>(me).is_some() && owner != self.player_id() {
            rows.push((
                "Make it your bunk".to_string(),
                PlayerCommand::TakeBunk { at },
            ));
        }
        rows
    }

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
