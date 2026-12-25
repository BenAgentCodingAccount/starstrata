//! Item kinds: thin helpers over the built-in definitions
//! ([`crate::game::defs::Defs::builtin`]).
//!
//! The item table lives in `assets/defs/items.ron`. A running game reads the
//! definitions stored in its own save (the `Defs` resource), so simulation
//! code uses that; these helpers read the built-in copy, for tests and for
//! code with no world at hand.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::defs::{Defs, ItemDef};
use crate::game::equipment::Contents;
use crate::game::world::{Item, Position};

/// The built-in definition of item kind `id`, if any.
pub fn item_kind(id: u16) -> Option<&'static ItemDef> {
    Defs::builtin().item(id)
}

/// `count` items of kind `id`, with the built-in `max_stack` (1 for an
/// unknown kind).
pub fn item_of_kind(id: u16, count: u16) -> crate::game::world::Item {
    Defs::builtin().new_item(id, count)
}

/// Split `take_count` off `item`'s stack, as a stack of its own in the same
/// place: on the same tile, or in the same container just after it.
/// `None` for 0, or when the stack is held in a hand or slot (a slot holds
/// one stack) or is nowhere; `item` itself when that is the whole stack.
/// The new stack gets a new `PersistId`; any claim on `item`
/// ([`crate::game::reservations::ReservedFor`]) stays on it alone.
pub fn split_item_stack(world: &mut World, item: Entity, take_count: u16) -> Option<Entity> {
    if take_count == 0 {
        return None;
    }
    let stack = *world.get::<Item>(item)?;
    if stack.stack_count <= take_count {
        return Some(item);
    }
    let at = world.get::<Position>(item).copied();
    let holder = match at {
        Some(_) => None,
        None => Some(container_holding(world, item)?),
    };
    world.get_mut::<Item>(item)?.stack_count -= take_count;
    let part = Item {
        stack_count: take_count,
        ..stack
    };
    let part = crate::game::spawn_with_id(world, part);
    match (at, holder) {
        (Some(at), _) => {
            world.entity_mut(part).insert(at);
        }
        (None, Some(holder)) => {
            if let Some(mut contents) = world.get_mut::<Contents>(holder) {
                let after = contents
                    .0
                    .iter()
                    .position(|&e| e == item)
                    .map_or(0, |i| i + 1);
                contents.0.insert(after, part);
            }
        }
        (None, None) => {}
    }
    Some(part)
}

/// Take `count` off `item`'s stack for good, lying or in a container; the
/// stack is gone with the last of it.
pub fn use_up(world: &mut World, item: Entity, count: u16) {
    let Some(mut stack) = world.get_mut::<Item>(item) else {
        return;
    };
    if stack.stack_count > count {
        stack.stack_count -= count;
        return;
    }
    if let Some(holder) = container_holding(world, item) {
        let mut holder = world.entity_mut(holder);
        let mut contents = holder.get_mut::<Contents>().expect("it holds `item`");
        contents.0.retain(|&e| e != item);
        // Nothing keeps an empty `Contents`.
        if contents.0.is_empty() {
            holder.remove::<Contents>();
        }
    }
    crate::game::equipment::despawn_tree(world, item);
}

/// The container `item` is in, if any.
fn container_holding(world: &World, item: Entity) -> Option<Entity> {
    crate::game::read::with::<Contents>(world)
        .find(|(_, c)| c.0.contains(&item))
        .map(|(e, _)| e.id())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::reservations::{reserve, ReservedFor};
    use crate::game::world::PersistId;
    use crate::game::GameEngine;

    fn steel_at(engine: &mut GameEngine, count: u16) -> Entity {
        let item = engine.defs().new_item(4, count);
        engine.spawn_with_id((Position::primary(3, 3), item))
    }

    fn count(engine: &GameEngine, item: Entity) -> u16 {
        engine.ecs.get::<Item>(item).unwrap().stack_count
    }

    #[test]
    fn nothing_or_the_whole_stack_splits_nothing_off() {
        let mut engine = GameEngine::new_with_test_room();
        let item = steel_at(&mut engine, 5);
        assert_eq!(split_item_stack(&mut engine.ecs, item, 0), None);
        assert_eq!(split_item_stack(&mut engine.ecs, item, 5), Some(item));
        assert_eq!(split_item_stack(&mut engine.ecs, item, 9), Some(item));
        assert_eq!(count(&engine, item), 5);
    }

    #[test]
    fn part_of_a_stack_on_the_floor_is_a_new_stack_there_unclaimed() {
        let mut engine = GameEngine::new_with_test_room();
        let item = steel_at(&mut engine, 5);
        reserve(&mut engine.ecs, item, 7, None);
        let part = split_item_stack(&mut engine.ecs, item, 2).unwrap();
        assert_ne!(part, item);
        assert_eq!((count(&engine, item), count(&engine, part)), (3, 2));
        assert_eq!(
            engine.ecs.get::<Position>(part),
            Some(&Position::primary(3, 3))
        );
        assert!(engine.ecs.get::<PersistId>(part).is_some());
        assert!(engine.ecs.get::<ReservedFor>(part).is_none());
        assert!(engine.ecs.get::<ReservedFor>(item).is_some(), "kept");
    }

    #[test]
    fn part_of_a_stack_in_a_container_goes_in_just_after_it() {
        let mut engine = GameEngine::new_with_test_room();
        let item = engine.spawn_with_id(engine.defs().new_item(4, 5));
        let other = engine.spawn_with_id(engine.defs().new_item(2, 1));
        let bag = engine.spawn_with_id((
            Position::primary(3, 3),
            engine.defs().new_item(4, 1),
            Contents(vec![item, other]),
        ));
        let part = split_item_stack(&mut engine.ecs, item, 1).unwrap();
        assert_eq!(
            engine.ecs.get::<Contents>(bag).unwrap().0,
            vec![item, part, other]
        );
        assert!(engine.ecs.get::<Position>(part).is_none());
        assert_eq!((count(&engine, item), count(&engine, part)), (4, 1));
    }

    #[test]
    fn a_stack_held_in_a_slot_is_not_split() {
        let mut engine = GameEngine::new_with_test_room();
        let item = engine.spawn_with_id(engine.defs().new_item(4, 5));
        assert_eq!(split_item_stack(&mut engine.ecs, item, 2), None);
        assert_eq!(count(&engine, item), 5);
    }

    #[test]
    fn item_kind_known() {
        let k = item_kind(2).expect("ration exists");
        assert_eq!(k.name, "Ration");
        assert_eq!(k.max_stack, 10);
    }

    #[test]
    fn item_kind_unknown() {
        assert!(item_kind(9999).is_none());
    }

    #[test]
    fn item_of_kind_uses_table() {
        let item = item_of_kind(2, 5);
        assert_eq!(item.item_type_id, 2);
        assert_eq!(item.stack_count, 5);
        assert_eq!(item.max_stack, 10);
    }

    #[test]
    fn item_of_kind_unknown_defaults_to_one() {
        let item = item_of_kind(9999, 3);
        assert_eq!(item.item_type_id, 9999);
        // For unknown items, max_stack defaults to 1, so stack_count is capped at 1
        assert_eq!(item.stack_count, 1);
        assert_eq!(item.max_stack, 1);
    }

    #[test]
    fn item_kind_steel_sheet() {
        let k = item_kind(4).expect("steel sheet exists");
        assert_eq!(k.name, "Steel Sheet");
        assert_eq!(k.max_stack, 20);
    }

    #[test]
    fn item_kind_cable_coil() {
        let k = item_kind(5).expect("cable coil exists");
        assert_eq!(k.name, "Cable Coil");
        assert_eq!(k.max_stack, 20);
    }

    #[test]
    fn item_kind_machine_parts() {
        let k = item_kind(6).expect("machine parts exists");
        assert_eq!(k.name, "Machine Parts");
        assert_eq!(k.max_stack, 5);
    }
}
