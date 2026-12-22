//! Floors that nothing holds up: a built tile (bare subfloor, a floor, or
//! anything standing on one) with no tile joined to it breaks up and falls
//! ([`collapse_system`]).
//!
//! **Joined:** any tile beside it on its level that is not a hole or space
//! (diagonals don't count); a wall, door, window, ladder or cable riser
//! right under it, which it rests on; or, for one of those, the floor right
//! above it. Ground holds up whatever is built on it.
//!
//! **What falls:** the tile comes apart into everything it cost, layer by
//! layer (what stood on the floor, the floor, the subfloor, the cables),
//! with its wall fixtures, a reactor or other object on it, and what a
//! construction site there had taken. Those parts and the loose items on it
//! (a storage unit's too) land on the first tile below, or beside it where
//! that blocks. People fall as through any hole
//! ([`crate::game::systems::fall_system`], right after).
//!
//! **With nothing below,** all the way down, the loose items are gone: no
//! level there could hold them. The parts drift to the nearest tile of its
//! own level, as a broken hull tile's do.
//!
//! Only a tile that changed can leave another hanging, so the system looks
//! at nothing but the tiles changed this tick ([`ChangedTiles`]) and those
//! touching them.
//!
//! Pure simulation: no rendering.

use bevy_ecs::entity::Entity;
use bevy_ecs::query::With;
use bevy_ecs::system::Resource;
use bevy_ecs::world::World;

use crate::game::blueprint::cancel_blueprint;
use crate::game::construction::{deconstruct, is_built};
use crate::game::defs::{Defs, RoomPart};
use crate::game::equipment::{despawn_tree, stock};
use crate::game::grid::{Grid, Grids};
use crate::game::heading::Heading;
use crate::game::objects::{object_at, rebuild_blocked};
use crate::game::schedule::with_grids;
use crate::game::structure_damage::auto::blueprints_on;
use crate::game::systems::{clear_site, nearest_free, settle_changed_tile, Notice};
use crate::game::world::{Item, PersistId, Position, TileKind, Underlay};

/// What the player is told when a tile of theirs falls.
pub const GAVE_WAY: &str = "A floor with nothing holding it gave way";

/// The tiles built, taken down or broken this tick, in the order it
/// happened. Filled by [`settle_changed_tile`] and drained by
/// [`collapse_system`] in the same tick, so it is never saved.
#[derive(Resource, Debug, Default)]
pub struct ChangedTiles(pub Vec<Position>);

/// Collapse system: see the module docs. A tile that falls may leave what
/// was joined to it from above or below hanging too, and that falls with it.
pub fn collapse_system(world: &mut World) {
    let Some(mut changed) = world.get_resource_mut::<ChangedTiles>() else {
        return;
    };
    let mut changed = std::mem::take(&mut changed.0);
    if changed.is_empty() {
        return;
    }
    with_grids(world, |world, grids| {
        while let Some(at) = changed.pop() {
            for near in touching(at) {
                let hangs = grids
                    .get(near.grid)
                    .is_some_and(|grid| unsupported(grid, world.resource::<Defs>(), near));
                if hangs {
                    collapse(world, grids, near);
                    changed.push(near);
                }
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

/// Whether the tile at `at` is built, and nothing is joined to it.
pub fn unsupported(grid: &Grid, defs: &Defs, at: Position) -> bool {
    let kind = |p: Position| grid.level(p.z)?.tile_map.tile(p.x, p.y);
    let Some(level) = grid.level(at.z) else {
        return false;
    };
    let Some(own) = kind(at) else { return false };
    if level.tile_map.underlay() == Underlay::Ground || !is_built(defs, own) {
        return false;
    }
    let solid = |p| kind(p).is_some_and(|k| !matches!(k, TileKind::Space | TileKind::Open));
    let vertical = |dz| at.z.checked_add(dz).map(|z| Position { z, ..at });
    let beside = Heading::ALL.into_iter().filter_map(|h| at.faced(h));
    let joined = beside.map(|(x, y)| at.with_xy(x, y)).any(solid)
        || (vertical(-1).and_then(kind)).is_some_and(|k| reaches_up(defs, k))
        || (reaches_up(defs, own) && vertical(1).is_some_and(solid));
    !joined
}

/// Whether `kind` stands from its floor to the level above, holding it up.
fn reaches_up(defs: &Defs, kind: TileKind) -> bool {
    defs.tile(kind).room == RoomPart::Bound
        || matches!(kind, TileKind::Ladder | TileKind::CableRiser)
}

/// Bring the tile at `at` down (see the module docs).
fn collapse(world: &mut World, grids: &mut Grids, at: Position) {
    for blueprint in blueprints_on(world, &[at]) {
        cancel_blueprint(world, blueprint);
    }
    let mut parts = clear_site(world, at);
    if let Some(object) = object_at(world, at) {
        let cost = world.resource::<Defs>().decoration(object.kind);
        parts.extend(cost.map_or(Vec::new(), |d| d.cost.clone()));
        world.despawn(object.entity);
        rebuild_blocked(world, grids);
    }
    let Some(grid) = grids.get_mut(at.grid) else {
        return;
    };
    let below = at.z.checked_sub(1).and_then(|z| grid.level(z));
    let below = below.and_then(|l| l.tile_map.tile(at.x, at.y));
    let Some(level) = grid.level_mut(at.z) else {
        return;
    };
    let map = &mut level.tile_map;
    loop {
        let defs = world.resource::<Defs>();
        if !map.tile(at.x, at.y).is_some_and(|k| is_built(defs, k)) {
            break;
        }
        parts.extend(deconstruct(defs, map, at.x, at.y, below).refund);
    }
    // A storage unit spills onto the tile; then everything loose there goes,
    // before settling would push it aside.
    crate::game::storage::sync_tile(world, at, map.tile(at.x, at.y));
    let loose = items_on(world, at);
    let lands = landing(grid, at);
    for item in loose {
        match lands {
            Some(to) => {
                world.entity_mut(item).insert(to);
            }
            None => despawn_tree(world, item),
        }
    }
    let Some(level) = grid.level_mut(at.z) else {
        return;
    };
    parts.extend(settle_changed_tile(world, &mut level.tile_map, at));
    if let Some(to) = lands.or_else(|| free_near(grid, at)) {
        for (item, count) in parts {
            stock::put_down(world, to, item, count);
        }
    }
    if grid.owner.is_player() {
        world.insert_resource(Notice(GAVE_WAY));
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
