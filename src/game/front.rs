//! What is used from the front only (`front_only` in `tiles.ron`): things
//! worked by hand (machines, the helm, storage, the recharger, the body
//! scanner). Whoever uses one stands
//! on the side it faces, by its front or a corner of it; building, mending
//! and taking it apart go on from any side.
//!
//! A front is *open* when someone can stand before it with no furniture in
//! the way. One that isn't can still be built, with a warning.

use crate::game::construction::SiteAction;
use crate::game::defs::Defs;
use crate::game::facing::builds;
use crate::game::grid::Grids;
use crate::game::heading::Heading;
use crate::game::level::Level;
use crate::game::pathfinding::crew_can_stand;
use crate::game::world::{TileKind, TileMap};

/// Said to someone using a thing from another side.
pub const WRONG_SIDE: &str = "Use it from the front";

/// The side a `kind` facing `facing` is used from; `None` when any side
/// does.
pub fn of(defs: &Defs, kind: TileKind, facing: Heading) -> Option<Heading> {
    defs.tile(kind).heading.front_only.then_some(facing)
}

/// The side the thing on the tile `(x, y)` of `map` is used from, if only
/// from one.
pub fn at(defs: &Defs, map: &TileMap, x: u16, y: u16) -> Option<Heading> {
    of(defs, map.tile(x, y)?, map.heading(x, y))
}

/// Whether someone on the tile `user` is on the `front` side of what is on
/// the tile next to theirs, `thing`.
pub fn reaches(front: Option<Heading>, thing: (u16, u16), user: (u16, u16)) -> bool {
    let away = |to: u16, from: u16| i32::from(to) - i32::from(from);
    let (dx, dy) = (away(user.0, thing.0), away(user.1, thing.1));
    front.is_none_or(|f| dx * i32::from(f.dx()) + dy * i32::from(f.dy()) > 0)
}

/// Whether anyone can stand before what is on `(x, y)`, on its `front`
/// side: furniture there is only in the way.
pub fn can_be_used(defs: &Defs, level: &Level, (x, y): (u16, u16), front: Option<Heading>) -> bool {
    front.is_none_or(|f| {
        f.step(x, y)
            .is_some_and(|(fx, fy)| crew_can_stand(defs, level, fx, fy))
    })
}

/// Whether the `front` of what is on `(x, y)` is open.
pub fn is_open(defs: &Defs, level: &Level, at: (u16, u16), front: Option<Heading>) -> bool {
    let furniture = |f: Heading| {
        f.step(at.0, at.1)
            .and_then(|(x, y)| level.tile_map.tile(x, y))
            .is_some_and(|kind| defs.tile(kind).heading.has_heading())
    };
    can_be_used(defs, level, at, front) && !front.is_some_and(furniture)
}

/// Whether what `action` builds on `at`, facing `facing`, would have its
/// front blocked.
pub fn would_be_blocked(
    defs: &Defs,
    level: &Level,
    at: (u16, u16),
    action: SiteAction,
    facing: Option<Heading>,
) -> bool {
    let front = builds(defs, action)
        .zip(facing)
        .and_then(|(kind, facing)| of(defs, kind, facing));
    !is_open(defs, level, at, front)
}

/// Turn everything whose front is blocked to its first open side, south,
/// north, east, then west; with none open it stays as it is. For the starting
/// world and for saves from before fronts mattered.
pub fn turn_to_open(defs: &Defs, grids: &mut Grids) {
    for grid in grids.iter_mut() {
        for (_, level) in grid.levels.iter_mut() {
            for (at, side) in better_sides(defs, level) {
                let _ = level.tile_map.set_heading(at.0, at.1, side);
            }
        }
    }
}

/// What on `level` has its front blocked but another side open, and that
/// side.
fn better_sides(defs: &Defs, level: &Level) -> Vec<((u16, u16), Heading)> {
    let map = &level.tile_map;
    let tiles = (0..map.height()).flat_map(|y| (0..map.width()).map(move |x| (x, y)));
    tiles
        .filter_map(|(x, y)| {
            let front = at(defs, map, x, y)?;
            let open = |side| is_open(defs, level, (x, y), Some(side));
            if open(front) {
                return None;
            }
            let side = Heading::ALL.into_iter().find(|&side| open(side))?;
            Some(((x, y), side))
        })
        .collect()
}

#[cfg(test)]
mod tests;
