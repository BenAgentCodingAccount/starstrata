//! Refineries and fabricators at work in view, for their progress bars.

use crate::game::engine::GameEngine;
use crate::game::grid::TRANSFORM_UNITS_PER_TILE as TILE;
use crate::game::world::Position;
use crate::game::{fabricator, refining};

/// A machine with its work begun.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MachineInView {
    /// The middle of its tile on the view grid, in 1/65536 tiles.
    pub middle: (i64, i64),
    /// How much of it is done, in percent.
    pub pct: u32,
}

impl GameEngine {
    /// Every refinery and fabricator with its work begun at the world level
    /// in view, by grid, kind and tile.
    pub fn machines_in_view(&self) -> Vec<MachineInView> {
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
            let begun = |(&at, done): (&(u16, u16), u32)| (done > 0).then_some(at);
            let refining = level.refining.iter().map(|(at, load)| (at, load.done));
            let making = level.fabricators.iter().map(|(at, its)| (at, its.done));
            for (x, y) in refining.chain(making).filter_map(begun) {
                if let Some(pct) = self.machine_pct(Position::new(grid.id, x, y, z)) {
                    let middle = pose.to_parent(middle(x), middle(y));
                    found.push(MachineInView { middle, pct });
                }
            }
        }
        found
    }

    /// How far the work at the refinery or fabricator at `at` is.
    fn machine_pct(&self, at: Position) -> Option<u32> {
        let (grids, defs) = (self.grids(), self.defs());
        match refining::status(grids, defs, at) {
            Some(refining::Status::Loaded { pct, .. }) => return Some(pct),
            Some(_) => return None,
            None => {}
        }
        match fabricator::status(grids, defs, at)? {
            fabricator::Status::Making { pct, .. } => Some(pct),
            _ => None,
        }
    }
}
