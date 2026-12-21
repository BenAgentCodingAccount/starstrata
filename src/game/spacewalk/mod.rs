//! Going outside: people on a grid's Space tiles.
//!
//! Space blocks walking for everything else ([`TileMap::is_blocked`]); a
//! person may still step onto a Space tile where they can hold on to the
//! hull: one that touches the grid's structure, corners included
//! ([`holds`]). They stay on that grid, so a ship that flies takes them
//! along. Nobody steps to where another grid's structure is, and there is
//! no letting go of one grid to reach another: that takes a dock.
//!
//! Someone whose hold went (the hull beside them was taken down) may drift
//! one tile at a time until they have one again, so nobody is ever stuck.
//!
//! What being out there does to them is the air's business: a Space tile
//! holds none ([`crate::game::medical::exposure`]).
//!
//! The possessed go out and in by walking. Crew never plan a way out; those
//! already outside may plan one along the hull, to get back in
//! ([`crate::game::pathfinding`]).

use crate::game::defs::Defs;
use crate::game::grid::{Grids, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::game::world::{Position, TileKind, TileMap};

/// The eight tiles round a tile.
const AROUND: [(i32, i32); 8] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (-1, 0),
    (1, 0),
    (-1, 1),
    (0, 1),
    (1, 1),
];

/// Whether `at` is out in space: a Space tile of its grid.
pub fn is_outside(grids: &Grids, at: Position) -> bool {
    map_of(grids, at).is_some_and(|map| map.tile(at.x, at.y) == Some(TileKind::Space))
}

/// Whether someone at `(x, y)` of `map` has structure (a tile that
/// `collides`) beside them, corners included, to hold on to.
pub fn holds(defs: &Defs, map: &TileMap, x: u16, y: u16) -> bool {
    AROUND.iter().any(|&(dx, dy)| {
        let (Ok(nx), Ok(ny)) = (
            u16::try_from(i32::from(x) + dx),
            u16::try_from(i32::from(y) + dy),
        ) else {
            return false;
        };
        map.tile(nx, ny).is_some_and(|k| defs.tile(k).collides)
    })
}

/// Whether someone at `here` can step out onto (or along) the Space tile
/// `to` beside it, on the same grid and level.
pub fn can_step(grids: &Grids, defs: &Defs, here: Position, to: Position) -> bool {
    if (here.grid, here.z) != (to.grid, to.z) || !is_outside(grids, to) {
        return false;
    }
    let Some(level) = grids.get(to.grid).and_then(|g| g.level(to.z)) else {
        return false;
    };
    let map = &level.tile_map;
    let adrift = is_outside(grids, here) && !holds(defs, map, here.x, here.y);
    (adrift || holds(defs, map, to.x, to.y))
        && !level.blocked_by_object(to.x, to.y)
        && !covered(grids, defs, to)
}

/// Whether another grid's structure is where the middle of `at` is.
fn covered(grids: &Grids, defs: &Defs, at: Position) -> bool {
    let Some(grid) = grids.get(at.grid) else {
        return false;
    };
    let middle = |v: u16| i64::from(v) * TILE + TILE / 2;
    let (x, y) = grid.transform.to_parent(middle(at.x), middle(at.y));
    let world_level = i32::from(grid.transform.level) + i32::from(at.z);
    let mut others = grids.in_sector(grid.sector).filter(|g| g.id != at.grid);
    others.any(|other| {
        let z = i16::try_from(world_level - i32::from(other.transform.level));
        let Some(level) = z.ok().and_then(|z| other.level(z)) else {
            return false;
        };
        let (ox, oy) = other.transform.from_parent(x, y);
        let tile = |v: i64| u16::try_from(v.div_euclid(TILE)).ok();
        let (Some(tx), Some(ty)) = (tile(ox), tile(oy)) else {
            return false;
        };
        let kind = level.tile_map.tile(tx, ty);
        kind.is_some_and(|k| defs.tile(k).collides)
    })
}

fn map_of(grids: &Grids, at: Position) -> Option<&TileMap> {
    Some(&grids.get(at.grid)?.level(at.z)?.tile_map)
}

#[cfg(test)]
mod tests;
