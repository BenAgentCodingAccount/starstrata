//! What a mining module is doing, for those who look at it or fly it.

use super::{bay_of, target};
use crate::game::defs::Defs;
use crate::game::grid::{Grid, Grids};
use crate::game::world::{Position, TileKind};

/// What a module is doing, or why it isn't.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Switched off at the helm.
    Off,
    /// It has no power.
    Unpowered,
    /// The hull behind it is gone, or there is no open floor behind that.
    NoBay,
    /// No rock with ore in reach.
    NoRock,
    /// None that is marked, and auto-mining is off.
    NoneMarked,
    /// Drilling the rock tile at `rock`, `pct` percent of it done.
    Drilling {
        rock: Position,
        kind: TileKind,
        pct: u32,
    },
}

impl Status {
    /// The line that says so.
    pub fn label(self, defs: &Defs) -> String {
        match self {
            Status::Off => "Mining: switched off at the helm".to_string(),
            Status::Unpowered => "Mining: no power".to_string(),
            Status::NoBay => "Mining: blocked, no open floor behind the hull".to_string(),
            Status::NoRock => "Mining: no rock in reach".to_string(),
            Status::NoneMarked => "Mining: no marked rock in reach".to_string(),
            Status::Drilling { kind, pct, .. } => {
                format!("Mining: {} {pct}%", defs.tile_name(kind))
            }
        }
    }
}

/// What the module at `at` is doing now; `None` where there is none.
pub fn status(grids: &Grids, defs: &Defs, at: Position) -> Option<Status> {
    let grid = grids.get(at.grid)?;
    let level = grid.level(at.z)?;
    if level.tile_map.tile(at.x, at.y) != Some(TileKind::MiningModule) {
        return None;
    }
    if !grid.mining_on {
        return Some(Status::Off);
    }
    if level.power.powered.binary_search(&at.xy()).is_err() {
        return Some(Status::Unpowered);
    }
    if bay_of(grids, defs, at).is_none() {
        return Some(Status::NoBay);
    }
    let Some(rock) = target(grids, defs, at) else {
        return Some(match grid.auto_mine {
            true => Status::NoRock,
            false => Status::NoneMarked,
        });
    };
    let kind = grids.get(rock.grid)?.level(rock.z)?;
    let kind = kind.tile_map.tile(rock.x, rock.y)?;
    let done = level.mining.get(&at.xy()).copied().unwrap_or(0);
    let pct = done / defs.mining().mine_ticks;
    Some(Status::Drilling { rock, kind, pct })
}

/// Every module on `grid`, lowest level first, then row by row.
pub fn modules(grid: &Grid) -> Vec<Position> {
    let mut found = Vec::new();
    for (z, level) in grid.levels.iter() {
        let map = &level.tile_map;
        let tiles = (0..map.height()).flat_map(|y| (0..map.width()).map(move |x| (x, y)));
        let here = tiles.filter(|&(x, y)| map.tile(x, y) == Some(TileKind::MiningModule));
        found.extend(here.map(|(x, y)| Position::new(grid.id, x, y, z)));
    }
    found
}
