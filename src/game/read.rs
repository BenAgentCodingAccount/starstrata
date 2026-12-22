//! Reading the world through `&World`.
//!
//! `World::query` needs `&mut World` (it registers the components it
//! names), so read-only accessors that used it had to take `&mut self`.
//! [`with`] reads the same entities through a shared borrow instead: it
//! walks only the archetypes that hold the component, so it costs about
//! what the query did.

use bevy_ecs::component::Component;
use bevy_ecs::world::{EntityRef, World};

/// Every entity that has a `C`, with its `C`: the read-only stand-in for
/// `world.query::<(EntityRef, &C)>()`. Read other components off the
/// [`EntityRef`] (`entity.get::<Position>()`).
///
/// The order is archetype by archetype, like a query's, and changes
/// across save and load the same way: sort before order can change a
/// result (AGENTS.md Rule #5).
pub fn with<C: Component>(world: &World) -> impl Iterator<Item = (EntityRef<'_>, &C)> {
    let id = world.components().component_id::<C>();
    world
        .archetypes()
        .iter()
        .filter(move |archetype| id.is_some_and(|id| archetype.contains(id)))
        .flat_map(|archetype| archetype.entities())
        .filter_map(move |entity| {
            let entity = world.entity(entity.id());
            entity.get::<C>().map(|c| (entity, c))
        })
}

/// Every entity that has a `C` and a `D`, with both: [`with`] that skips
/// whole archetypes without a `D` (loose items, say, and not the many in
/// containers).
pub fn with_both<C: Component, D: Component>(
    world: &World,
) -> impl Iterator<Item = (EntityRef<'_>, &C, &D)> {
    let c = world.components().component_id::<C>();
    let d = world.components().component_id::<D>();
    world
        .archetypes()
        .iter()
        .filter(move |a| [c, d].iter().all(|id| id.is_some_and(|id| a.contains(id))))
        .flat_map(|archetype| archetype.entities())
        .filter_map(move |entity| {
            let entity = world.entity(entity.id());
            Some((entity, entity.get::<C>()?, entity.get::<D>()?))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::grid::GridId;
    use crate::game::world::{Decoration, Item, Position};

    #[test]
    fn finds_every_entity_with_the_component_and_no_other() {
        let mut world = World::new();
        let at = Position::new(GridId(0), 1, 2, 0);
        let a = world.spawn((at, Item::new(1, 1, 5))).id();
        let b = world.spawn(Item::new(2, 3, 5)).id();
        world.spawn(at);
        world.spawn((at, Decoration { kind: 1 }));
        let mut found: Vec<_> = with::<Item>(&world)
            .map(|(e, item)| (e.id(), item.item_type_id, e.get::<Position>().copied()))
            .collect();
        found.sort_by_key(|f| f.1);
        assert_eq!(found, [(a, 1, Some(at)), (b, 2, None)]);
        let both: Vec<_> = with_both::<Item, Position>(&world)
            .map(|(e, item, p)| (e.id(), item.item_type_id, *p))
            .collect();
        assert_eq!(both, [(a, 1, at)]);
    }

    #[test]
    fn a_component_never_added_finds_nothing() {
        let world = World::new();
        assert_eq!(with::<Item>(&world).count(), 0);
    }
}
