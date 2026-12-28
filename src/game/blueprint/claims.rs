//! What is claimed for every blueprint, gone through once: for a pass over
//! many of them, which would otherwise go through every claimed stack for
//! each.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::needs::{less, wares};
use super::{all_claimed, blueprint_of, Claimed, Need};
use crate::game::fast_hash::FastMap;

/// The claimed stacks by whom they are for. Good for as long as nothing in
/// the world changes.
pub struct Claims(FastMap<u64, Vec<Claimed>>);

impl Claims {
    pub fn of(world: &World) -> Self {
        let mut all: FastMap<u64, Vec<Claimed>> = FastMap::default();
        for stack in all_claimed(world) {
            all.entry(stack.claim.owner).or_default().push(stack);
        }
        Self(all)
    }

    /// Those for `id`.
    pub(super) fn of_plan(&self, id: u64) -> &[Claimed] {
        self.0.get(&id).map_or(&[], Vec::as_slice)
    }

    /// Whether all that the blueprint `bp` needs is staged by it
    /// ([`super::missing`]).
    pub fn has_all(&self, world: &World, bp: Entity) -> bool {
        blueprint_of(world, bp).is_some_and(|(id, at, blueprint)| {
            let staged = self.of_plan(id).iter().filter(|c| c.is_staged(at));
            less(&blueprint.needs, wares(staged)).is_empty()
        })
    }

    /// [`super::unclaimed_missing`], for `bp`.
    pub fn unclaimed_missing(&self, world: &World, bp: Entity) -> Vec<Need> {
        let Some((id, at, blueprint)) = blueprint_of(world, bp) else {
            return Vec::new();
        };
        let there = |c: &&Claimed| c.claim.hauler.is_some() || c.is_staged(at);
        less(
            &blueprint.needs,
            wares(self.of_plan(id).iter().filter(there)),
        )
    }
}
