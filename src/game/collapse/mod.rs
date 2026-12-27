//! Pieces of a grid that nothing holds up: built tiles (bare subfloor,
//! floors, and anything standing on them) cut off from the rest of their
//! grid break up and fall ([`collapse_system`]).
//!
//! **A piece** is every tile joined to another of it: beside it on its
//! level (diagonals don't count), or above or below it with a wall, door,
//! window, ladder or cable riser between them ([`pieces`]). The grid's
//! largest piece holds, and the largest on each level (unless it is a lone
//! tile), and any on the ground or with rock in it. Any other falls whole,
//! be it one tile or half a ship.
//!
//! **What falls:** each tile comes apart into everything it cost, layer by
//! layer (what stood on the floor, the floor, the subfloor, the cables),
//! with its wall fixtures, a reactor or other object on it, and what a
//! construction site there had taken. Those parts and the loose items on it
//! (a storage unit's too) land on the first tile below that did not fall
//! too, or beside it where that blocks. People fall as through any hole
//! ([`crate::game::systems::fall_system`], right after).
//!
//! **With nothing below,** all the way down, the loose items are gone: no
//! level there could hold them. The parts drift to the nearest tile of
//! their own level, as a broken hull tile's do.
//!
//! Only a tile that changed can cut a piece off, so the system looks at a
//! grid only when one of its tiles changed this tick ([`ChangedTiles`]),
//! and only at the pieces touching those.
//!
//! Pure simulation: no rendering.

use bevy_ecs::entity::Entity;
use bevy_ecs::query::With;
use bevy_ecs::system::Resource;
use bevy_ecs::world::World;

use crate::game::blueprint::cancel_blueprint;
use crate::game::construction::{deconstruct, is_built};
use crate::game::crafting::parts::{self, InstalledPart};
use crate::game::defs::Defs;
use crate::game::equipment::{despawn_tree, stock};
use crate::game::grid::{Grid, Grids};
use crate::game::heading::Heading;
use crate::game::objects::{object_at, rebuild_blocked};
use crate::game::schedule::with_grids;
use crate::game::structure_damage::auto::blueprints_on;
use crate::game::systems::{clear_site, nearest_free, settle_changed_tile, Notice};
use crate::game::world::{Item, PersistId, Position, TileKind};

pub mod pieces;

/// What the player is told when a piece of theirs falls.
pub const GAVE_WAY: &str = "Floors with nothing holding them gave way";

/// The tiles built, taken down or broken this tick, in the order it
/// happened. Filled by [`settle_changed_tile`] and drained by
/// [`collapse_system`] in the same tick, so it is never saved.
#[derive(Resource, Debug, Default)]
pub struct ChangedTiles(pub Vec<Position>);

/// Collapse system: see the module docs.
pub fn collapse_system(world: &mut World) {
    let Some(mut changed) = world.get_resource_mut::<ChangedTiles>() else {
        return;
    };
    let changed = std::mem::take(&mut changed.0);
    if changed.is_empty() {
        return;
    }
    let mut on: Vec<_> = changed.iter().map(|p| p.grid).collect();
    on.sort_unstable();
    on.dedup();
    with_grids(world, |world, grids| {
        for &at in &changed {
            parts::tile_changed(world, grids, at);
        }
        for id in on {
            let here = changed.iter().filter(|p| p.grid == id);
            let near: Vec<Position> = here.flat_map(|&p| touching(p)).collect();
            let Some(grid) = grids.get(id) else { continue };
            let falls = pieces::hanging(grid, world.resource::<Defs>(), &near);
            if !falls.is_empty() {
                collapse(world, grids, &falls);
            }
        }
        // What fell is settled here, not noted for the next tick.
        world.resource_mut::<ChangedTiles>().0.clear();
    });
}

/// `at`, the four tiles beside it, and those above and below.
fn touching(at: Position) -> impl Iterator<Item = Position> {
    let beside = Heading::ALL.into_iter().filter_map(move |h| at.faced(h));
    let beside = beside.map(move |(x, y)| at.with_xy(x, y));
    let levels = [1, -1].into_iter().filter_map(move |dz| {
        let z = at.z.checked_add(dz)?;
        Some(Position { z, ..at })
    });
    std::iter::once(at).chain(beside).chain(levels)
}

/// What came off one tile that fell.
struct Fallen {
    from: Position,
    /// What it was built from.
    parts: Vec<(u16, u16)>,
    /// What was fitted into it.
    fitted: Vec<InstalledPart>,
    /// What lay on it, lifted off the map.
    loose: Vec<Entity>,
}

/// Bring the tiles `falls` of one grid down (see the module docs): all of
/// them first, so nothing lands on a tile about to go too.
fn collapse(world: &mut World, grids: &mut Grids, falls: &[Position]) {
    let fallen: Vec<Fallen> = falls
        .iter()
        .map(|&at| take_apart(world, grids, at))
        .collect();
    let Some(grid) = falls.first().and_then(|at| grids.get(at.grid)) else {
        return;
    };
    for tile in fallen {
        let lands = landing(grid, tile.from);
        for item in tile.loose {
            match lands {
                Some(to) => {
                    world.entity_mut(item).insert(to);
                }
                None => despawn_tree(world, item),
            }
        }
        if let Some(to) = lands.or_else(|| free_near(grid, tile.from)) {
            for (item, count) in tile.parts {
                stock::put_down(world, to, item, count);
            }
            parts::put_down(world, to, tile.fitted);
        }
    }
    if let Some(&at) = falls.first() {
        crate::game::activity::build::fell(world, at, falls.len());
    }
    if grid.owner.is_player() {
        world.insert_resource(Notice(GAVE_WAY));
    }
}

/// Take the tile at `at` down to nothing, with all that is on it.
fn take_apart(world: &mut World, grids: &mut Grids, at: Position) -> Fallen {
    for blueprint in blueprints_on(world, &[at]) {
        cancel_blueprint(world, blueprint);
    }
    let (mut parts, mut fitted) = clear_site(world, at);
    if let Some(object) = object_at(world, at) {
        fitted.extend(parts::lift(world, object.entity).0);
        let cost = world.resource::<Defs>().decoration(object.kind);
        parts.extend(cost.map_or(Vec::new(), |d| d.cost.clone()));
        world.despawn(object.entity);
        rebuild_blocked(world, grids);
    }
    let below = grids.get(at.grid).and_then(|g| {
        let level = g.level(at.z.checked_sub(1)?)?;
        level.tile_map.tile(at.x, at.y)
    });
    let level = grids.get_mut(at.grid).and_then(|g| g.level_mut(at.z));
    let Some(level) = level else {
        return Fallen {
            from: at,
            parts,
            fitted,
            loose: Vec::new(),
        };
    };
    let map = &mut level.tile_map;
    loop {
        let defs = world.resource::<Defs>();
        if !map.tile(at.x, at.y).is_some_and(|k| is_built(defs, k)) {
            break;
        }
        parts.extend(deconstruct(defs, map, at.x, at.y, below).refund);
    }
    // A storage unit spills onto the tile; then everything loose there is
    // lifted, before settling would push it aside.
    crate::game::storage::sync_tile(world, at, crate::game::storage::Stands::on(map, &at));
    let loose = items_on(world, at);
    for &item in &loose {
        world.entity_mut(item).remove::<Position>();
    }
    parts.extend(settle_changed_tile(world, map, at));
    fitted.extend(parts::lift_loose(world.resource::<Defs>(), level, at));
    Fallen {
        from: at,
        parts,
        fitted,
        loose,
    }
}

/// The loose items on `at`, in `PersistId` order.
fn items_on(world: &mut World, at: Position) -> Vec<Entity> {
    let mut query = world.query_filtered::<(Entity, &Position, &PersistId), With<Item>>();
    let mut found: Vec<(u64, Entity)> = query
        .iter(world)
        .filter(|(_, p, _)| **p == at)
        .map(|(e, _, id)| (id.0, e))
        .collect();
    found.sort_unstable();
    found.into_iter().map(|(_, e)| e).collect()
}

/// Where things falling from `at` land: the first tile below that is not a
/// hole or space, or the nearest free one beside it. `None` when there is
/// nothing all the way down.
fn landing(grid: &Grid, at: Position) -> Option<Position> {
    let mut to = at;
    loop {
        to.z = to.z.checked_sub(1)?;
        let kind = grid.level(to.z)?.tile_map.tile(to.x, to.y)?;
        if !matches!(kind, TileKind::Open | TileKind::Space) {
            return free_near(grid, to);
        }
    }
}

/// `at`, or where it blocks (its tile, or an object on it) the nearest tile
/// of its level that does not and is not a hole.
fn free_near(grid: &Grid, at: Position) -> Option<Position> {
    let level = grid.level(at.z)?;
    let free = |x, y| !level.is_blocked(x, y) && level.tile_map.tile(x, y) != Some(TileKind::Open);
    if free(at.x, at.y) {
        return Some(at);
    }
    let size = (level.tile_map.width(), level.tile_map.height());
    nearest_free(size, (at.x, at.y), free).map(|(x, y)| at.with_xy(x, y))
}

#[cfg(test)]
mod tests;
