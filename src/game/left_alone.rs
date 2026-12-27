//! Things the player wants left where they are: crew who find their own
//! work never haul, use or eat an item with [`LeftAlone`] on it. What
//! someone is told to do, or does possessed, goes ahead all the same, and
//! the mark goes once the whole stack is picked up.

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::jobs::{self, JobAssignment, JobStage};
use crate::game::persist_index::by_id;
use crate::game::read;
use crate::game::reservations::ReservedFor;
use crate::game::world::Item;

/// On an item crew leave alone. Saved.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeftAlone;

/// Have crew leave the item with `PersistId` `id` alone, or not any more.
/// Whoever was going for it stops.
pub fn set(world: &mut World, id: u64, on: bool) {
    let Some(item) = by_id(world, id).filter(|&e| world.get::<Item>(e).is_some()) else {
        return;
    };
    if !on {
        world.entity_mut(item).remove::<LeftAlone>();
        return;
    }
    let going: Vec<Entity> = read::with::<JobAssignment>(world)
        .filter(|(_, a)| a.stage == JobStage::Fetch)
        .filter(|(_, a)| a.job.fetches().is_some_and(|(_, item)| item == id))
        .map(|(e, _)| e.id())
        .collect();
    for who in going {
        jobs::abort(world, who);
    }
    let mut item = world.entity_mut(item);
    item.remove::<ReservedFor>().insert(LeftAlone);
}
