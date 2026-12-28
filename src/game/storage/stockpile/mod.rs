//! Stockpiles: tiles on the player's grids marked to keep things of a kind
//! ([`StockpileFilter`]; what each takes is `stockpiles.ron`). Idle crew
//! carry loose items there ([`crate::game::jobs::board`], the lowest of
//! jobs); where each goes is [`Stockpiles::target`].
//!
//! A stockpile tile is a tile someone can stand on, or a storage unit's
//! (what is brought goes into the unit). Each level keeps its own
//! ([`crate::game::level::Level::stockpiles`], saved), so a zone moves and
//! goes with its grid. A tile that stops being one of those (a wall built
//! on it) keeps its mark, but nothing is brought there until it is one
//! again.

use bevy_ecs::world::World;

use crate::game::blueprint::designate::rect_tiles;
pub use crate::game::defs::StockpileFilter;
use crate::game::grid::Grids;
use crate::game::pawn_orders::can_stand;
use crate::game::world::Position;
use crate::game::Defs;

mod nearest;
mod target;

pub use nearest::KnownPiles;
pub use target::Stockpiles;

#[cfg(test)]
mod tests;

/// Whether `at` can be a stockpile tile: on one of the player's grids, a
/// tile someone can stand on or a storage unit's.
pub fn can_hold(world: &World, grids: &Grids, at: Position) -> bool {
    let players = grids.get(at.grid).is_some_and(|g| g.owner.is_player());
    players
        && (can_stand(world.resource::<Defs>(), grids, at) || super::unit_at(world, at).is_some())
}

/// What the stockpile on `at` takes, if it is one.
pub fn filter_at(grids: &Grids, at: Position) -> Option<StockpileFilter> {
    let level = grids.get(at.grid)?.level(at.z)?;
    level.stockpiles.get(&at.xy()).copied()
}

/// The tiles from `a` to `b` (a rectangle on `a`'s grid and level) that
/// marking them `filter` would change: those that can hold a stockpile and
/// are not one of `filter` already; with `None` (taking stockpiles away),
/// the stockpile tiles.
pub fn plan(
    world: &World,
    grids: &Grids,
    a: Position,
    b: Position,
    filter: Option<StockpileFilter>,
) -> Vec<Position> {
    let changes = |&p: &Position| match filter {
        Some(f) => filter_at(grids, p) != Some(f) && can_hold(world, grids, p),
        None => filter_at(grids, p).is_some(),
    };
    rect_tiles(a, b).into_iter().filter(changes).collect()
}

/// Mark the tiles `tiles` (from [`plan`]) `filter`, or take their
/// stockpile away with `None`. Returns how many changed.
pub fn mark(grids: &mut Grids, tiles: &[Position], filter: Option<StockpileFilter>) -> usize {
    let mut changed = 0;
    for at in tiles {
        let Some(level) = grids.get_mut(at.grid).and_then(|g| g.level_mut(at.z)) else {
            continue;
        };
        let was = match filter {
            Some(f) => level.stockpiles.insert(at.xy(), f),
            None => level.stockpiles.remove(&at.xy()),
        };
        changed += usize::from(was != filter);
    }
    changed
}

/// Every stockpile tile on the player's grids and what it takes, by
/// `(grid, z, y, x)`.
pub fn zones(grids: &Grids) -> Vec<(Position, StockpileFilter)> {
    let mut all: Vec<(Position, StockpileFilter)> = grids
        .iter()
        .filter(|g| g.owner.is_player())
        .flat_map(|g| {
            g.levels.iter().flat_map(move |(z, level)| {
                let tiles = level.stockpiles.iter();
                tiles.map(move |(&(x, y), &f)| (Position::new(g.id, x, y, z), f))
            })
        })
        .collect();
    all.sort_unstable_by_key(|&(p, _)| order(p));
    all
}

/// The order tiles are taken in when nothing else decides.
pub(crate) fn order(p: Position) -> (u16, i16, u16, u16) {
    (p.grid.0, p.z, p.y, p.x)
}
