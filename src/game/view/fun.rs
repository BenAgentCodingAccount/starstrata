//! Read-only view of the fun people have ([`crate::game::fun`]).

use bevy_ecs::entity::Entity;

use crate::game::fun::{self, Fun, Pastime};
use crate::game::world::{PlayerCommand, Position};
use crate::game::GameEngine;

/// How much fun someone has had lately.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FunView {
    /// In percent.
    pub pct: u8,
    /// What they do for it now.
    pub doing: Option<&'static str>,
    /// Bored enough to mind it.
    pub bored: bool,
}

impl GameEngine {
    /// How much fun `who` has had; `None` for those who never need any.
    pub fn fun_of(&self, who: Entity) -> Option<FunView> {
        let had = self.ecs.get::<Fun>(who)?;
        let doing = fun::doing(&self.ecs, self.grids(), who);
        Some(FunView {
            pct: had.pct(),
            doing: doing.map(|(what, _)| match what {
                Pastime::Arcade => "at the arcade",
                Pastime::Cards => "playing cards",
                Pastime::Sitting => "sitting down",
            }),
            bored: had.pct() < self.defs().day.fun.bored_below,
        })
    }

    /// What the possessed person can do for fun at `at`, from where they
    /// stand.
    pub(super) fn fun_by_hand(&self, at: Position) -> Option<(String, PlayerCommand)> {
        let what = fun::can_play(&self.ecs, self.grids(), self.player()?, at)?;
        let label = match what {
            Pastime::Arcade => "Play the arcade",
            Pastime::Cards => "Play cards",
            Pastime::Sitting => "Sit down here",
        };
        Some((label.to_string(), PlayerCommand::Play { at }))
    }

    /// The game the possessed person faces, for them to play.
    pub fn game_ahead(&self) -> Option<PlayerCommand> {
        let me = self.player()?;
        let here = self.player_position()?;
        let way = *self.ecs.get::<crate::game::heading::Heading>(me)?;
        let (x, y) = here.faced(way)?;
        let at = here.with_xy(x, y);
        let what = fun::can_play(&self.ecs, self.grids(), me, at)?;
        (what != Pastime::Sitting).then_some(PlayerCommand::Play { at })
    }
}
