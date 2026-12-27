//! The moving parts under the rules: take an item (or part of its stack)
//! out of where it is, put it somewhere, split and merge stacks, and drop
//! what depended on an emptied slot. They trust the caller to have checked
//! the move ([`super::fit::room`]); each keeps the invariants in
//! [`super::components`].

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::carried::contents;
use super::place::Target;
use super::{Contents, EquipSlot, Equipment, Location};
use crate::game::defs::Defs;
use crate::game::spawn_with_id;
use crate::game::world::{Item, Position};

/// Where a moved item comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Source {
    /// Lying on the ground (it has a `Position`).
    Ground,
    /// Carried by the mover, there.
    Carried(Location),
}

/// Take `take` of `item`'s stack from `source` and return the entity that
/// now holds them, placed nowhere: `item` itself when it is the whole
/// stack, else a new stack split off with a new `PersistId`.
pub(crate) fn lift(
    world: &mut World,
    who: Entity,
    item: Entity,
    source: Source,
    take: u16,
) -> Entity {
    let stack = world.get::<Item>(item).map_or(0, |i| i.stack_count);
    if take < stack {
        // The part taken is a new stack, claimed by nobody; what is left
        // keeps any claim.
        return split(world, item, take);
    }
    // Moving the whole stack takes off any claim on it, but for its
    // hauler's.
    crate::game::reservations::handled(world, who, item);
    world
        .entity_mut(item)
        .remove::<crate::game::left_alone::LeftAlone>();
    match source {
        Source::Ground => {
            let mut item = world.entity_mut(item);
            item.remove::<(Position, crate::game::spots::Spot)>();
        }
        Source::Carried(at) => remove_from(world, who, at, item),
    }
    item
}

/// Split `take` (less than its count) off `item`'s stack into a new
/// entity, placed nowhere, with a new `PersistId`.
fn split(world: &mut World, item: Entity, take: u16) -> Entity {
    let mut it = world.get_mut::<Item>(item).expect("an item");
    it.stack_count -= take;
    let part = Item {
        stack_count: take,
        ..*it
    };
    spawn_with_id(world, part)
}

/// Take `item` out of `at` without moving it anywhere.
fn remove_from(world: &mut World, who: Entity, at: Location, item: Entity) {
    match at {
        Location::Worn(slot) => {
            if let Some(mut equipment) = world.get_mut::<Equipment>(who) {
                equipment.set(slot, None);
            }
        }
        Location::In(container) => {
            let mut entity = world.entity_mut(container);
            let now_empty = entity.get_mut::<Contents>().is_some_and(|mut c| {
                c.0.retain(|&e| e != item);
                c.0.is_empty()
            });
            if now_empty {
                entity.remove::<Contents>();
            }
        }
    }
}

/// Put the lifted `part` at `target` of `who`: into an empty slot, onto
/// the slot's stack of the same kind, or into a container after topping up
/// its stacks of the same kind in stored order. A part merged away whole
/// is despawned.
pub(crate) fn put(world: &mut World, who: Entity, part: Entity, target: Target) {
    match target {
        Target::Slot(slot) => {
            let held = world.get::<Equipment>(who).and_then(|e| e.get(slot));
            match held {
                Some(held) => {
                    merge_into(world, part, held);
                }
                None => {
                    if let Some(mut equipment) = world.get_mut::<Equipment>(who) {
                        equipment.set(slot, Some(part));
                    }
                }
            }
        }
        Target::Container(container) => {
            let stacks: Vec<Entity> = contents(world, container).to_vec();
            for stack in stacks {
                if !merge_into(world, part, stack) {
                    return;
                }
            }
            match world.get_mut::<Contents>(container) {
                Some(mut c) => c.0.push(part),
                None => {
                    world.entity_mut(container).insert(Contents(vec![part]));
                }
            }
        }
    }
}

/// Move as many of `part`'s items as fit onto `stack` when both are the
/// same kind. Despawns `part` and returns false when none are left.
fn merge_into(world: &mut World, part: Entity, stack: Entity) -> bool {
    let (Some(&from), Some(&onto)) = (world.get::<Item>(part), world.get::<Item>(stack)) else {
        return true;
    };
    if from.item_type_id != onto.item_type_id || stack == part {
        return true;
    }
    let n = from.stack_count.min(onto.space_remaining());
    if let Some(mut onto) = world.get_mut::<Item>(stack) {
        onto.stack_count += n;
    }
    if n == from.stack_count {
        world.despawn(part);
        return false;
    }
    if let Some(mut from) = world.get_mut::<Item>(part) {
        from.stack_count -= n;
    }
    true
}

/// Put the lifted `item` on the ground at `at`.
pub(crate) fn lay_down(world: &mut World, item: Entity, at: Position) {
    world.entity_mut(item).insert(at);
}

/// After `emptied` was emptied, drop at `at` whatever was in a slot that
/// requires it (`slots.ron`), and so on down: taking off the jumpsuit drops
/// the ID, belt and pockets, as in tg. Containers keep their contents.
pub(crate) fn drop_dependents(world: &mut World, who: Entity, emptied: EquipSlot, at: Position) {
    let dependents: Vec<EquipSlot> = {
        let defs = world.resource::<Defs>();
        EquipSlot::ALL
            .into_iter()
            .filter(|&s| defs.slot(s).requires == Some(emptied))
            .collect()
    };
    for slot in dependents {
        let held = world.get::<Equipment>(who).and_then(|e| e.get(slot));
        if let Some(item) = held {
            remove_from(world, who, Location::Worn(slot), item);
            lay_down(world, item, at);
            drop_dependents(world, who, slot, at);
        }
    }
}

/// Despawn `item` and everything inside it.
pub(crate) fn despawn_tree(world: &mut World, item: Entity) {
    for inner in contents(world, item).to_vec() {
        despawn_tree(world, inner);
    }
    world.despawn(item);
}
