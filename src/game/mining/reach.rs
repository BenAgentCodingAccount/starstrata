//! Which rock a mining module works on next.

use crate::game::defs::Defs;
use crate::game::grid::{Grids, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::game::world::{Position, TileKind, TileMap};

/// What is mined before what.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Turn {
    Marked,
    Vein,
    Rock,
}

/// When the tile at `(x, y)` is mined; `None` if it is not to be.
fn turn(defs: &Defs, map: &TileMap, auto: bool, (x, y): (u16, u16)) -> Option<Turn> {
    let kind = map.tile(x, y).filter(|&k| defs.is_ore_rock(k))?;
    match kind {
        _ if map.is_marked(x, y) => Some(Turn::Marked),
        _ if !auto => None,
        TileKind::OreVein => Some(Turn::Vein),
        _ => Some(Turn::Rock),
    }
}

/// The rock tile a module at `at` works on, of those within `range_tiles`,
/// middle to middle, in the quarter in front of it, on any grid of its
/// sector at its world level: the nearest the player has marked, else, with
/// its ship on auto-mine, the nearest of a vein, else the nearest rock. Ties
/// go to the lowest grid, then `(y, x)`.
pub fn target(grids: &Grids, defs: &Defs, at: Position) -> Option<Position> {
    let grid = grids.get(at.grid)?;
    let facing = grid.level(at.z)?.tile_map.heading(at.x, at.y);
    let range = i64::from(defs.mining().range_tiles);
    let middle = |v: u16| i64::from(v) * TILE + TILE / 2;
    let (mx, my) = (middle(at.x), middle(at.y));
    let from = grid.transform.to_parent(mx, my);
    let ahead = grid.transform.to_parent(
        mx + i64::from(facing.dx()) * TILE,
        my + i64::from(facing.dy()) * TILE,
    );
    let world_level = i32::from(grid.transform.level) + i32::from(at.z);
    let auto = grid.auto_mine;
    let mut best: Option<((Turn, i64), Position)> = None;
    for other in grids.in_sector(grid.sector) {
        let z = i16::try_from(world_level - i32::from(other.transform.level)).ok();
        let Some((z, level)) = z.and_then(|z| Some((z, other.level(z)?))) else {
            continue;
        };
        let map = &level.tile_map;
        // The module's middle and the way it faces, in the other's tiles.
        let (cx, cy) = other.transform.from_parent(from.0, from.1);
        let (ax, ay) = other.transform.from_parent(ahead.0, ahead.1);
        let (fx, fy) = (ax - cx, ay - cy);
        let span = |c: i64, size: u16| {
            let tile = c.div_euclid(TILE);
            let end = (tile + range + 1).clamp(0, i64::from(size));
            (tile - range).clamp(0, i64::from(size)) as u16..end as u16
        };
        for y in span(cy, map.height()) {
            for x in span(cx, map.width()) {
                let Some(turn) = turn(defs, map, auto, (x, y)) else {
                    continue;
                };
                let (dx, dy) = (middle(x) - cx, middle(y) - cy);
                let (forward, side) = (dx * fx + dy * fy, dx * fy - dy * fx);
                let away = dx * dx + dy * dy;
                let reached =
                    forward > 0 && side.abs() <= forward && away <= (range * TILE) * (range * TILE);
                if reached && best.is_none_or(|(b, _)| (turn, away) < b) {
                    best = Some(((turn, away), Position::new(other.id, x, y, z)));
                }
            }
        }
    }
    best.map(|(_, rock)| rock)
}
