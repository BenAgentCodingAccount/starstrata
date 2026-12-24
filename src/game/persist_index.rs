//! Finding an entity by its `PersistId` at once ([`by_id`]), without
//! looking through the world. Whatever gives an entity its id notes it here
//! ([`note`]); a `PersistId` never changes and is never used again, so an
//! entry is right for good. Not saved: loading notes every entity afresh.

use bevy_ecs::entity::Entity;
use bevy_ecs::system::Resource;
use bevy_ecs::world::World;

use crate::game::fast_hash::FastMap;
use crate::game::read;
use crate::game::world::PersistId;

/// How many entries there may be before those of things gone are cleared.
const FIRST_CLEARING: usize = 4096;

/// Each noted `PersistId`'s entity, some of them gone since.
#[derive(Resource, Debug)]
struct PersistIndex {
    entities: FastMap<u64, Entity>,
    /// Clear the gone out at this many entries.
    clear_at: usize,
}

impl Default for PersistIndex {
    fn default() -> Self {
        Self {
            entities: FastMap::default(),
            clear_at: FIRST_CLEARING,
        }
    }
}

/// `entity` was given the `PersistId` `id`.
pub(crate) fn note(world: &mut World, id: u64, entity: Entity) {
    let mut index = world.remove_resource::<PersistIndex>().unwrap_or_default();
    if index.entities.len() >= index.clear_at {
        index.entities.retain(|_, e| world.get_entity(*e).is_some());
        index.clear_at = FIRST_CLEARING.max(2 * index.entities.len());
    }
    index.entities.insert(id, entity);
    world.insert_resource(index);
}

/// The entity with `PersistId` `id`. One that was never noted (a test's,
/// spawned by hand) is looked for.
pub(crate) fn by_id(world: &World, id: u64) -> Option<Entity> {
    let index = world.get_resource::<PersistIndex>();
    if let Some(&entity) = index.and_then(|i| i.entities.get(&id)) {
        let still = world.get::<PersistId>(entity).is_some_and(|p| p.0 == id);
        return still.then_some(entity);
    }
    read::with::<PersistId>(world)
        .find(|(_, p)| p.0 == id)
        .map(|(e, _)| e.id())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::GameEngine;

    /// `by_id` as it would be without the index.
    fn looked_for(world: &World, id: u64) -> Option<Entity> {
        read::with::<PersistId>(world)
            .find(|(_, p)| p.0 == id)
            .map(|(e, _)| e.id())
    }

    #[test]
    fn everyone_and_everything_is_found_by_id_in_play_and_once_loaded() {
        let mut engine = GameEngine::new_demo_scene();
        for _ in 0..50 {
            engine.tick();
        }
        let loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
        for world in [&engine.ecs, &loaded.ecs] {
            for id in 0..world.resource::<crate::game::engine::NextPersistId>().0 {
                assert_eq!(by_id(world, id), looked_for(world, id), "{id}");
            }
        }
    }

    #[test]
    fn what_is_gone_is_not_found_and_its_entries_are_cleared() {
        let mut world = World::new();
        let first = world.spawn(PersistId(1)).id();
        note(&mut world, 1, first);
        for id in 2..=2 * FIRST_CLEARING as u64 {
            let e = world.spawn(PersistId(id)).id();
            note(&mut world, id, e);
            world.despawn(e);
            assert_eq!(by_id(&world, id), None);
        }
        assert!(world.resource::<PersistIndex>().entities.len() <= FIRST_CLEARING);
        assert_eq!(by_id(&world, 1), Some(first));
        let unnoted = world.spawn(PersistId(99_999)).id();
        assert_eq!(by_id(&world, 99_999), Some(unnoted), "looked for");
    }
}
