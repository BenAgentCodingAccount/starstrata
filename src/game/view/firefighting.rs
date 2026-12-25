//! Fighting fires, for viewports: what a click sprays, and the sprays to
//! draw.

use crate::game::engine::GameEngine;
use crate::game::fire::extinguish;
use crate::game::world::{PlayerCommand, Position};

impl GameEngine {
    /// The command with which the player sprays what burns on (or beside)
    /// the tile `(x, y)` in view: with a fire extinguisher in the hand they
    /// use, in its reach.
    pub fn spray_at(&self, x: u16, y: u16) -> Option<PlayerCommand> {
        let player = self.player()?;
        let hand = crate::game::equipment::carried::active_stack(&self.ecs, player)?;
        let from = *self.ecs.get::<Position>(player)?;
        let to = from.with_xy(x, y);
        let near = |f: &Position| {
            (f.grid, f.z) == (to.grid, to.z) && f.x.abs_diff(x) + f.y.abs_diff(y) <= 1
        };
        if !extinguish::is_extinguisher(&self.ecs, hand)
            || !extinguish::reaches(&self.ecs, self.grids(), from, to)
            || !self.fires().iter().any(near)
        {
            return None;
        }
        let off = |a: u16, b: u16| (i32::from(a) - i32::from(b)) as i8;
        Some(PlayerCommand::Spray {
            dx: off(x, from.x),
            dy: off(y, from.y),
        })
    }

    /// The sprays from extinguishers in the last few ticks, and how many
    /// ticks ago each was.
    pub fn sprays(&self) -> Vec<(extinguish::Spray, u64)> {
        let now = self.tick_count();
        let all = self.ecs.get_resource::<extinguish::Sprays>();
        let all = all.map_or(&[][..], |s| &s.0);
        all.iter()
            .map(|&s| (s, now.saturating_sub(s.tick)))
            .collect()
    }
}
