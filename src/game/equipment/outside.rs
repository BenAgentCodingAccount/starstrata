//! Containers nobody carries that a character can reach into: a container
//! item lying on the ground, and a storage unit
//! ([`super::StorageUnit`]).
//!
//! In reach means on the same grid and level, on the character's tile or
//! one of the eight around it, whichever way they face: an opened
//! container stays open while its opener turns, and closes once they walk
//! away. Picking a container itself up keeps the narrower pick-up reach
//! (the tile and the three in front). A locker is not reached
//! into from behind, a recharger only from its front ([`crate::game::front`]).
//!
//! The rules ([`super::rules`]) move items into and out of these as into
//! carried containers; what is inside one has no `Position` and is named
//! by its `Contents`, as in a carried container.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::carried::contents;
use super::{Carried, Location, StorageUnit};
use crate::game::defs::{Defs, StorageDef};
use crate::game::read;
use crate::game::storage;
use crate::game::world::{Item, PersistId, Position};

/// How far, in tiles each way, a character reaches into an outside
/// container.
pub const REACH: i32 = 1;

/// What `container` holds, if it is a container: its item kind's
/// `storage`, or for a storage unit its tile kind's.
pub fn storage_def(world: &World, container: Entity) -> Option<&StorageDef> {
    if let Some(tile) = storage::unit_def(world, container) {
        return tile.storage.as_ref();
    }
    let it = world.get::<Item>(container)?;
    let defs = world.resource::<Defs>();
    defs.item(it.item_type_id)?.storage.as_ref()
}

/// Whether `at` is within [`REACH`] of `who`, on their grid and level.
pub fn in_reach(world: &World, who: Entity, at: &Position) -> bool {
    let Some(me) = world.get::<Position>(who) else {
        return false;
    };
    let dx = i32::from(at.x) - i32::from(me.x);
    let dy = i32::from(at.y) - i32::from(me.y);
    at.grid == me.grid && at.z == me.z && dx.abs() <= REACH && dy.abs() <= REACH
}

/// Whether `who`, within reach of the container `it` on `at`, is on the
/// side it is used from ([`crate::game::front`]).
fn from_its_side(world: &World, who: Entity, it: Entity, at: &Position) -> bool {
    let access = world.get::<StorageUnit>(it).map(|u| u.access);
    let me = world.get::<Position>(who);
    me.is_some_and(|me| access.is_none_or(|a| a.reaches(at.xy(), me.xy())))
}

/// The outside containers `who` can reach into, by `PersistId`: each
/// placed entity (it has a `Position`) that is a container.
pub fn reachable(world: &World, who: Entity) -> Vec<Entity> {
    let mut found: Vec<(u64, Entity)> = read::with::<Position>(world)
        .filter(|(e, pos)| in_reach(world, who, pos) && storage_def(world, e.id()).is_some())
        .filter(|(e, pos)| from_its_side(world, who, e.id(), pos))
        .filter_map(|(e, _)| e.get::<PersistId>().map(|p| (p.0, e.id())))
        .collect();
    found.sort_unstable();
    found.into_iter().map(|(_, e)| e).collect()
}

/// Everything inside the outside containers `who` can reach, depth-first
/// in stored order, as [`Carried`] rows (depth 1 directly inside).
pub fn inside_reach(world: &World, who: Entity) -> Vec<Carried> {
    let mut out = Vec::new();
    for root in reachable(world, who) {
        push_inside(world, root, 1, &mut out);
    }
    out
}

/// Where `item` lies, or the container it is in stands; `None` when someone
/// has it on them.
pub fn place_of(world: &World, item: Entity) -> Option<Position> {
    let mut at = item;
    loop {
        if let Some(&here) = world.get::<Position>(at) {
            return Some(here);
        }
        let mut holders = read::with::<super::Contents>(world);
        at = holders.find(|(_, c)| c.0.contains(&at))?.0.id();
    }
}

/// The containers standing on tile `at` (its storage unit, boxes on the
/// floor), by `PersistId`.
pub fn containers_at(world: &World, at: Position) -> Vec<Entity> {
    let mut found: Vec<(u64, Entity)> = read::with::<Position>(world)
        .filter(|(e, pos)| **pos == at && storage_def(world, e.id()).is_some())
        .filter_map(|(e, _)| Some((e.get::<PersistId>()?.0, e.id())))
        .collect();
    found.sort_unstable();
    found.into_iter().map(|(_, e)| e).collect()
}

/// Everything inside `container`, depth-first in stored order.
pub fn inside(world: &World, container: Entity) -> Vec<Carried> {
    let mut out = Vec::new();
    push_inside(world, container, 1, &mut out);
    out
}

fn push_inside(world: &World, container: Entity, depth: u8, out: &mut Vec<Carried>) {
    for &inner in contents(world, container) {
        out.push(Carried {
            item: inner,
            at: Location::In(container),
            depth,
        });
        push_inside(world, inner, depth + 1, out);
    }
}

/// Where `item` is inside a container `who` can reach, if it is.
pub fn find(world: &World, who: Entity, item: Entity) -> Option<Carried> {
    inside_reach(world, who)
        .into_iter()
        .find(|c| c.item == item)
}

/// The item with `PersistId` `id` inside a container `who` can reach.
pub fn find_by_id(world: &World, who: Entity, id: u64) -> Option<Carried> {
    inside_reach(world, who)
        .into_iter()
        .find(|c| world.get::<PersistId>(c.item).is_some_and(|p| p.0 == id))
}

/// The container with `PersistId` `id` that `who` can put things into
/// without carrying it: an outside container in reach, or a container
/// inside one.
pub fn container_by_id(world: &World, who: Entity, id: u64) -> Option<Entity> {
    let has_id = |e: Entity| world.get::<PersistId>(e).is_some_and(|p| p.0 == id);
    reachable(world, who)
        .into_iter()
        .find(|&e| has_id(e))
        .or_else(|| find_by_id(world, who, id).map(|c| c.item))
        .filter(|&e| storage_def(world, e).is_some())
}
