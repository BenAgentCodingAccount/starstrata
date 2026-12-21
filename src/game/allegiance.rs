//! Whose side a person is on: the player's, nobody's, or a faction's,
//! by the same [`GridOwner`] grids use. Only the player's people can be
//! possessed and given orders; a faction's are hostile to everyone else
//! ([`GridOwner::is_hostile_to`]).

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::grid::GridOwner;

/// A person's side. Saved. Someone without one is the player's (the
/// crew and anyone made before sides existed).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Allegiance(pub GridOwner);

impl Default for Allegiance {
    fn default() -> Self {
        Self(GridOwner::Player)
    }
}

/// Whose side `who` is on.
pub fn allegiance_of(world: &World, who: Entity) -> GridOwner {
    world.get::<Allegiance>(who).copied().unwrap_or_default().0
}

/// Whether `a` and `b` are on sides hostile to each other.
pub fn are_hostile(world: &World, a: Entity, b: Entity) -> bool {
    allegiance_of(world, a).is_hostile_to(allegiance_of(world, b))
}
