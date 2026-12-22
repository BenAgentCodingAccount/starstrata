//! Refineries at work in view, for their progress bars.

use crate::game::engine::GameEngine;
use crate::game::grid::TRANSFORM_UNITS_PER_TILE as TILE;
use crate::game::refining::{status, Status};
use crate::game::world::Position;

/// A refinery with a load begun.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefineryInView {
    /// The middle of its tile on the view grid, in 1/65536 tiles.
    pub middle: (i64, i64),
    /// How much of its load is done, in percent.
    pub pct: u32,
}

impl GameEngine {
    /// Every refinery with a load begun at the world level in view, by grid
    /// and tile.
    pub fn refineries_in_view(&self) -> Vec<RefineryInView> {
        let view = self.view_grid();
        let world_level = view.transform.level + self.view_z();
        let mut found = Vec::new();
        for grid in self.grids().in_sector(view.sector) {
            let z = world_level - grid.transform.level;
            let Some(level) = grid.level(z) else {
                continue;
            };
            let pose = grid.transform.relative_to(&view.transform);
            let middle = |v: u16| i64::from(v) * TILE + TILE / 2;
            for (&(x, y), _) in level.refining.iter().filter(|(_, load)| load.done > 0) {
                let at = Position::new(grid.id, x, y, z);
                if let Some(Status::Loaded { pct, .. }) = status(self.grids(), self.defs(), at) {
                    let middle = pose.to_parent(middle(x), middle(y));
                    found.push(RefineryInView { middle, pct });
                }
            }
        }
        found
    }
}
