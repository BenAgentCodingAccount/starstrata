//! [`Places`]: who is on each tile, looked up once for a whole system that
//! moves nobody. `crew_plan_system` asks about a tile or two for nearly
//! everyone at work, and each answer would mean going through all people.

use std::sync::OnceLock;

use bevy_ecs::entity::Entity;
use bevy_ecs::system::Resource;
use bevy_ecs::world::World;

use crate::game::fast_hash::FastMap;
use crate::game::people::people;
use crate::game::world::Position;

/// Where every person is, found when first asked for. In the world only
/// while [`while_nobody_moves`] runs; only who is where is kept, so what
/// they do may change meanwhile.
#[derive(Resource, Debug, Default)]
pub(super) struct Places(OnceLock<FastMap<Position, Vec<Entity>>>);

impl Places {
    /// Everyone at `at`, in no fixed order.
    pub fn at(&self, world: &World, at: Position) -> &[Entity] {
        let find = || {
            let mut places: FastMap<Position, Vec<Entity>> = FastMap::default();
            for e in people(world) {
                if let Some(&at) = e.get::<Position>() {
                    places.entry(at).or_default().push(e.id());
                }
            }
            places
        };
        self.0.get_or_init(find).get(&at).map_or(&[], Vec::as_slice)
    }
}

/// Run `plan`, which neither moves a person nor adds or removes one, with
/// [`super::is_taken`] answering from one look at where everyone is.
pub fn while_nobody_moves(world: &mut World, plan: impl FnOnce(&mut World)) {
    world.insert_resource(Places::default());
    plan(world);
    world.remove_resource::<Places>();
}
