//! What a refinery is doing, for those who look at it.

use super::runs;
use crate::game::defs::Defs;
use crate::game::grid::Grids;
use crate::game::world::{Position, TileKind};

/// What a refinery is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Nothing in it.
    Empty,
    /// `count` of the item kind `ore` in it, `pct` percent done. It
    /// `stopped` when it is off or has no power.
    Loaded {
        ore: u16,
        count: u16,
        pct: u32,
        stopped: bool,
    },
}

impl Status {
    /// The line that says so.
    pub fn label(self, defs: &Defs) -> String {
        match self {
            Status::Empty => "Empty: needs ore".to_string(),
            Status::Loaded {
                ore,
                count,
                pct,
                stopped,
            } => {
                let stopped = if stopped { " (stopped)" } else { "" };
                format!("Refining: {count} {} {pct}%{stopped}", defs.item_name(ore))
            }
        }
    }
}

/// What the refinery at `at` is doing; `None` where there is none.
pub fn status(grids: &Grids, defs: &Defs, at: Position) -> Option<Status> {
    let level = grids.get(at.grid)?.level(at.z)?;
    if level.tile_map.tile(at.x, at.y) != Some(TileKind::Refinery) {
        return None;
    }
    let Some(load) = level.refining.get(&at.xy()) else {
        return Some(Status::Empty);
    };
    let recipe = defs.refining.recipe(load.ore)?;
    Some(Status::Loaded {
        ore: load.ore,
        count: load.count,
        pct: load.done * 100 / load.work(recipe).max(1),
        stopped: !runs(level, at.xy()),
    })
}
