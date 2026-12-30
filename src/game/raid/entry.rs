//! Finding the raiders a way in: a free airlock, else a stretch of outer
//! wall with a room behind it. Either way with open space straight out for
//! their ship to come in, safe air behind, and somebody of the player's to
//! be reached from there.

use bevy_ecs::world::World;

use super::craft;
use crate::game::allegiance::allegiance_of;
use crate::game::defs::Defs;
use crate::game::dock::{port_normal, PortRef};
use crate::game::grid::{Grid, GridId, Grids, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::game::medical::exposure::{air_at, exposure_dressed, Dressed};
use crate::game::medical::Body;
use crate::game::pawn_orders::path_to;
use crate::game::people::people;
use crate::game::rng::SimRng;
use crate::game::spacewalk;
use crate::game::world::{Position, TileKind, TileMap};

/// How many places that look right are looked into for a way to somebody.
const TRIES: usize = 24;

/// A way into `target` with room to come in from `far` tiles out, any of
/// them that will do: free airlocks (`true`) or walls, in the order of
/// `kinds`. With `held`, somebody can hold on to the hull just outside it.
pub(crate) fn choose(
    world: &World,
    grids: &Grids,
    target: GridId,
    (kinds, far, held): (&[bool], u16, bool),
    rng: &mut SimRng,
) -> Option<PortRef> {
    let grid = grids.get(target)?;
    let somebody = nearest_people(world, grids, target);
    for &airlocks in kinds {
        let mut ways = ways(grid, airlocks);
        ways.retain(|w| !airlocks || grids.docks.link_at(w.position()).is_none());
        let mut tries = TRIES;
        let mut hulls: Vec<(i16, Vec<(i64, i64)>)> = Vec::new();
        while !ways.is_empty() && tries > 0 {
            let way = ways.swap_remove(rng.range(0, ways.len() as u32 - 1) as usize);
            if !hulls.iter().any(|h| h.0 == way.z) {
                hulls.push((way.z, hull(grids, grid, way.z)));
            }
            let hull = hulls.iter().find(|h| h.0 == way.z);
            if !hull.is_some_and(|h| is_clear(&h.1, &way, far)) {
                continue;
            }
            if held && landings(world.resource::<Defs>(), grids, &way).is_empty() {
                continue;
            }
            tries -= 1;
            if leads_in(world, grids, &way, &somebody) {
                return Some(way);
            }
        }
    }
    None
}

/// Every airlock onto space of `grid`, or every wall between space and a
/// floor, level by level.
fn ways(grid: &Grid, airlocks: bool) -> Vec<PortRef> {
    let mut out = Vec::new();
    for (z, level) in grid.levels.iter() {
        let map = &level.tile_map;
        for y in 0..map.height() {
            for x in 0..map.width() {
                let normal = match airlocks {
                    true => port_normal(map, x, y),
                    false => wall_normal(map, x, y),
                };
                let port = normal.map(|normal| PortRef {
                    grid: grid.id,
                    tile: (x, y),
                    z,
                    normal,
                });
                out.extend(port.filter(|p| {
                    let inner = inner(p);
                    !map.is_blocked(inner.x, inner.y) && !level.blocked_by_object(inner.x, inner.y)
                }));
            }
        }
    }
    out
}

/// The side of the wall at `(x, y)` that is space, if just one is and it fills its tile.
fn wall_normal(map: &TileMap, x: u16, y: u16) -> Option<(i8, i8)> {
    if map.tile(x, y) != Some(TileKind::Wall) || map.shape(x, y).is_some() {
        return None;
    }
    let is_space = |&(dx, dy): &(i8, i8)| {
        let side = |v: u16, d: i8| v.checked_add_signed(i16::from(d));
        match (side(x, dx), side(y, dy)) {
            (Some(x), Some(y)) => matches!(map.tile(x, y), None | Some(TileKind::Space)),
            _ => true,
        }
    };
    let sides = [(0, -1), (1, 0), (0, 1), (-1, 0)];
    let mut open = sides.iter().filter(|s| is_space(s));
    match (open.next(), open.next()) {
        (Some(&one), None) => Some(one),
        _ => None,
    }
}

/// The tile behind `way`.
pub(crate) fn inner(way: &PortRef) -> Position {
    let back = |v: u16, n: i8| v.checked_add_signed(-i16::from(n)).unwrap_or(u16::MAX);
    way.position().with_xy(
        back(way.tile.0, way.normal.0),
        back(way.tile.1, way.normal.1),
    )
}

/// Where people coming over to `way` can take hold: the tile outside it, then
/// those beside that along the hull, two either side. None when it is not
/// free itself.
pub(super) fn landings(defs: &Defs, grids: &Grids, way: &PortRef) -> Vec<Position> {
    let (nx, ny) = (i16::from(way.normal.0), i16::from(way.normal.1));
    let at = |aside: i16| {
        let x = way.tile.0.checked_add_signed(nx - ny * aside)?;
        let y = way.tile.1.checked_add_signed(ny + nx * aside)?;
        let at = way.position().with_xy(x, y);
        spacewalk::can_stay(grids, defs, at).then_some(at)
    };
    match at(0) {
        Some(_) => [0, 1, -1, 2, -2].into_iter().filter_map(at).collect(),
        None => Vec::new(),
    }
}

/// The middle of every tile that is something on the world level of `z` of
/// `target`, of any grid in its sector, in `target`'s own space.
fn hull(grids: &Grids, target: &Grid, z: i16) -> Vec<(i64, i64)> {
    let world_level = i32::from(target.transform.level) + i32::from(z);
    let middle = |v: u16| i64::from(v) * TILE + TILE / 2;
    let mut out = Vec::new();
    for grid in grids.in_sector(target.sector) {
        let same = |z: i16| i32::from(grid.transform.level) + i32::from(z) == world_level;
        for (_, level) in grid.levels.iter().filter(|(z, _)| same(*z)) {
            let map = &level.tile_map;
            for y in 0..map.height() {
                for x in 0..map.width() {
                    if map.tile(x, y) != Some(TileKind::Space) {
                        let (wx, wy) = grid.transform.to_parent(middle(x), middle(y));
                        out.push(target.transform.from_parent(wx, wy));
                    }
                }
            }
        }
    }
    out
}

/// Whether nothing of `hull` is where the ship would come in, from `far`
/// tiles out.
fn is_clear(hull: &[(i64, i64)], way: &PortRef, far: u16) -> bool {
    let middle = |v: u16| i64::from(v) * TILE + TILE / 2;
    let (px, py) = (middle(way.tile.0), middle(way.tile.1));
    let (nx, ny) = (i64::from(way.normal.0), i64::from(way.normal.1));
    let end = i64::from(far + craft::LENGTH + 1) * TILE;
    !hull.iter().any(|&(x, y)| {
        let (dx, dy) = (x - px, y - py);
        let (out, side) = (dx * nx + dy * ny, dx * ny - dy * nx);
        // Beside it is fine: a hair less than a whole tile, for rounding.
        out > TILE / 2 && out < end && side.abs() < (craft::HALF_WIDTH + 1) * TILE - TILE / 16
    })
}

/// Whether there is good air behind `way` and a way from there to one of
/// `somebody`.
fn leads_in(world: &World, grids: &Grids, way: &PortRef, somebody: &[Position]) -> bool {
    let defs = world.resource::<Defs>();
    let from = inner(way);
    let body = Body::whole(Default::default());
    let air = air_at(grids, from);
    exposure_dressed(&defs.medical, &air, &body, &Dressed::default()).harmless()
        && somebody
            .iter()
            .any(|&to| path_to(defs, grids, from, to, false).is_some())
}

/// Where the player's people are aboard `target` and what is docked to it.
fn nearest_people(world: &World, grids: &Grids, target: GridId) -> Vec<Position> {
    let root = grids.docks.root(target);
    let mut all: Vec<Position> = people(world)
        .filter(|e| allegiance_of(world, e.id()).is_player())
        .filter_map(|e| e.get::<Position>().copied())
        .filter(|at| grids.docks.root(at.grid) == root)
        .collect();
    all.sort_unstable_by_key(|p| (p.grid != target, p.grid.0, p.z, p.y, p.x));
    // One who can be reached is enough, and they are mostly together.
    all.truncate(3);
    all
}
