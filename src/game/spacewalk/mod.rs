//! Going outside: people on a grid's Space tiles.
//!
//! Space blocks walking for everything else ([`TileMap::is_blocked`]); a
//! person may still step onto a Space tile where they can hold on to the
//! hull: one that touches the grid's structure, corners included
//! ([`holds`]). They stay on that grid, so a ship that flies takes them
//! along. Nobody steps to where another grid's structure is. Letting go is a
//! push into open space ([`push_off`]): they are on no grid then, and drift
//! ([`drift`]) until a hull is within reach.
//!
//! Someone whose hold went (the hull beside them was taken down) may drift
//! one tile at a time until they have one again, so nobody is ever stuck.
//!
//! What being out there does to them is the air's business: a Space tile
//! holds none ([`crate::game::medical::exposure`]).
//!
//! The possessed go out and in by walking, dressed for it or not. Crew plan a way out only dressed
//! for it ([`is_suited`]), when ordered or for work out there
//! ([`crate::game::jobs::outside`]); those outside may always plan one along
//! the hull and back in ([`crate::game::pathfinding`]). They go through a
//! sealed airlock without unsealing it ([`through_lock`]).

pub mod drift;
pub mod drive;
pub mod push_off;

mod catching;

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::defs::Defs;
use crate::game::grid::{GridId, Grids, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::game::heading::Heading;
use crate::game::medical::exposure::dressed;
use crate::game::world::{Position, TileKind, TileMap, TileState};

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
    // Nobody leaves a ship under way.
    if grids.sector_of(to.grid).is_under_way() && !is_outside(grids, here) {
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

/// Whether someone can stay on the Space tile `at`, holding on to the hull.
pub fn can_stay(grids: &Grids, defs: &Defs, at: Position) -> bool {
    let Some(level) = grids.get(at.grid).and_then(|g| g.level(at.z)) else {
        return false;
    };
    is_outside(grids, at)
        && holds(defs, &level.tile_map, at.x, at.y)
        && !level.blocked_by_object(at.x, at.y)
        && !covered(grids, defs, at)
}

/// Whether `at` is a sealed airlock someone can go through by cycling it:
/// it takes them in on one side and lets them out on the other, and stays
/// sealed. Only for the possessed, the suited, and those out in space already. A
/// docked port's is unsealed instead ([`crate::game::airlock`]), but for one
/// that would let the air out.
pub fn through_lock(grids: &Grids, defs: &Defs, at: Position) -> bool {
    let Some(level) = grids.get(at.grid).and_then(|g| g.level(at.z)) else {
        return false;
    };
    let state = level.tile_map.state(at.x, at.y);
    matches!(state, Some(TileState::Airlock { sealed: true }))
        && defs.tile(TileKind::Airlock).walkable
        && !level.blocked_by_object(at.x, at.y)
        && grids
            .docks
            .link_at(at)
            .is_none_or(|link| crate::game::dock::lets_air_out(grids, link))
        && !crate::game::sector::trip::kept_shut(grids, at)
}

/// Whether `who` is dressed for going outside: a sealed suit and helmet,
/// and a tank with gas in it to breathe from.
pub fn is_suited(world: &World, who: Entity) -> bool {
    let dressed = dressed(world, who);
    dressed.gear.sealed && dressed.tank.is_some()
}

/// Whether another grid's structure is where the middle of `at` is.
pub fn covered(grids: &Grids, defs: &Defs, at: Position) -> bool {
    let tile = (i64::from(at.x), i64::from(at.y));
    covered_tile(grids, defs, at.grid, at.z, tile)
}

/// [`covered`], for a tile that may be off the map of level `z` of `id`.
fn covered_tile(grids: &Grids, defs: &Defs, id: GridId, z: i16, (x, y): (i64, i64)) -> bool {
    let Some(grid) = grids.get(id) else {
        return false;
    };
    let middle = |v: i64| v * TILE + TILE / 2;
    let (x, y) = grid.transform.to_parent(middle(x), middle(y));
    let world_level = i32::from(grid.transform.level) + i32::from(z);
    let mut others = grids.in_sector(grid.sector).filter(|g| g.id != id);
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

/// How far off another grid may be and still be in the way of what is thrown.
const CLEAR_TILES: i64 = 200;

/// Whether what is thrown from `at` that `way` flies off: the tile beside it
/// is space, and nothing of this grid or another is in line with it.
pub fn is_clear(grids: &Grids, defs: &Defs, at: Position, way: Heading) -> bool {
    let next = at.faced(way).map(|(x, y)| at.with_xy(x, y));
    let Some(map) = map_of(grids, at).filter(|_| next.is_some_and(|n| is_outside(grids, n))) else {
        return false;
    };
    let (dx, dy) = way.offset();
    let line = (1..=CLEAR_TILES).map(|n| {
        let on = |v: u16, d: i8| i64::from(v) + i64::from(d) * n;
        (on(at.x, dx), on(at.y, dy))
    });
    let mut line = line.map(|(x, y)| {
        let own = u16::try_from(x).ok().zip(u16::try_from(y).ok());
        let kind = own.and_then(|(x, y)| map.tile(x, y));
        let built = kind.is_some_and(|k| defs.tile(k).collides);
        built || covered_tile(grids, defs, at.grid, at.z, (x, y))
    });
    !line.any(|built| built)
}

fn map_of(grids: &Grids, at: Position) -> Option<&TileMap> {
    Some(&grids.get(at.grid)?.level(at.z)?.tile_map)
}

#[cfg(test)]
mod drift_tests;
#[cfg(test)]
pub(crate) mod test_kit;
#[cfg(test)]
pub(crate) mod tests;
