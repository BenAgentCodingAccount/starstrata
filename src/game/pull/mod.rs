//! Pulling (`docs/design/medical.md`, decision 19): the player takes hold
//! of a person or a loose item beside them, and it follows one tile
//! behind, into the tile they step off. Stepping onto a pulled item's own
//! tile leaves it there, under the puller and still held, as walking over
//! any item does; it follows again from the next step.
//!
//! [`Pulling`] sits on the puller and names what they pull by `PersistId`.
//! `movement_system` takes the `Pull` command ([`set`]) and, after each
//! step, brings the pulled thing along ([`follow`]). The hold breaks when
//! the thing is no longer beside the tile left behind (it walked off), or
//! when the puller goes down (`downed_input_system`). Up and down stairs and
//! ladders, and through a dock, it comes along ([`joins`]).

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::equipment::outside::in_reach;
use crate::game::grid::Grids;
use crate::game::medical::Body;
use crate::game::read;
use crate::game::world::{Item, Path, PersistId, Position};

/// What this entity pulls, by `PersistId`. Saved.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pulling(pub u64);

/// The entity with `PersistId` `id`, if it can be pulled: a person (it
/// has a body) or an item, lying loose on a tile.
fn pullable(world: &World, id: u64) -> Option<Entity> {
    read::with::<Position>(world)
        .filter(|(e, _)| e.get::<PersistId>().is_some_and(|p| p.0 == id))
        .find(|(e, _)| e.contains::<Body>() || e.contains::<Item>())
        .map(|(e, _)| e.id())
}

/// `who` takes hold of `target` (a `PersistId`) when it can be pulled and
/// is beside them; `None` lets go. Taking hold of something else lets go
/// of what was held. Returns whether `who` now pulls `target`.
pub fn set(world: &mut World, who: Entity, target: Option<u64>) -> bool {
    world.entity_mut(who).remove::<Pulling>();
    let Some(id) = target else {
        return false;
    };
    let Some(thing) = pullable(world, id).filter(|&t| t != who) else {
        return false;
    };
    let at = *world
        .get::<Position>(thing)
        .expect("pullable things are placed");
    if !in_reach(world, who, &at) {
        return false;
    }
    world.entity_mut(who).insert(Pulling(id));
    true
}

/// After `who` stepped off `left`: what they pull moves onto it, when it
/// is beside that tile (on its grid and level); otherwise the hold breaks.
/// An item `who` stepped onto stays where it is, still held.
/// A pulled person's own path is dropped (they were moved off it).
pub fn follow(world: &mut World, grids: &Grids, who: Entity, left: Position) {
    let Some(&Pulling(id)) = world.get::<Pulling>(who) else {
        return;
    };
    let now = world.get::<Position>(who).copied();
    if now == Some(left) {
        return;
    }
    let thing = pullable(world, id);
    let at = thing.and_then(|t| world.get::<Position>(t).copied());
    let (Some(thing), Some(at)) = (thing, at) else {
        world.entity_mut(who).remove::<Pulling>();
        return;
    };
    // Stepped onto the pulled item: it stays put, under the puller.
    if now == Some(at) && world.get::<Item>(thing).is_some() {
        return;
    }
    if !joins(grids, at, left) {
        world.entity_mut(who).remove::<Pulling>();
        return;
    }
    world.entity_mut(thing).insert(left);
    crate::game::reservations::handled(world, who, thing);
    if let Some(mut path) = world.get_mut::<Path>(thing) {
        path.0.clear();
    }
}

/// Whether something at `at` can be pulled onto `to`: a tile beside it, one
/// a level up or down there, for stairs and ladders lead no further, or the
/// port across a dock.
fn joins(grids: &Grids, at: Position, to: Position) -> bool {
    let near = at.grid == to.grid
        && at.z.abs_diff(to.z) <= 1
        && at.x.abs_diff(to.x) <= 1
        && at.y.abs_diff(to.y) <= 1;
    near || grids
        .docks
        .across(at)
        .is_some_and(|port| port.position() == to)
}

/// What `who` pulls, by `PersistId`.
pub fn pulling(world: &World, who: Entity) -> Option<u64> {
    world.get::<Pulling>(who).map(|p| p.0)
}

#[cfg(test)]
mod tests;
