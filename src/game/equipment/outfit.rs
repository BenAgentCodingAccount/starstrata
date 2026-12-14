//! Dressing a new character in their outfit (`outfits.ron`): spawning the
//! worn items and what starts inside them, with `PersistId`s in the order
//! the outfit lists them, so a new game is the same every time.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::{Contents, Equipment};
use crate::game::defs::{Defs, Who};
use crate::game::routine::CrewRole;
use crate::game::spawn_with_id;

/// Give `who` an [`Equipment`] (if they have none) and put on the outfit
/// for `kind` and `role` (`Defs::outfit`), when there is one (and a
/// `Defs` resource). The outfit
/// was checked to fit when the defs loaded, so each item goes straight in
/// its slot. Slots already filled are left as they are.
pub fn dress(world: &mut World, who: Entity, kind: Who, role: Option<CrewRole>) {
    if world.get::<Equipment>(who).is_none() {
        world.entity_mut(who).insert(Equipment::default());
    }
    let outfit = world
        .get_resource::<Defs>()
        .and_then(|d| d.outfit(kind, role).cloned());
    let Some(outfit) = outfit else {
        return;
    };
    for worn in &outfit.worn {
        let taken = world
            .get::<Equipment>(who)
            .is_some_and(|e| e.get(worn.slot).is_some());
        if taken {
            continue;
        }
        let item = spawn_item(world, worn.item, 1)[0];
        let mut inside = Vec::new();
        for &(kind, count) in &worn.contents {
            inside.extend(spawn_item(world, kind, count));
        }
        if !inside.is_empty() {
            world.entity_mut(item).insert(Contents(inside));
        }
        if let Some(mut equipment) = world.get_mut::<Equipment>(who) {
            equipment.set(worn.slot, Some(item));
        }
    }
}

/// Spawn `count` items of `kind` placed nowhere, in stacks of at most the
/// kind's `max_stack`.
fn spawn_item(world: &mut World, kind: u16, count: u16) -> Vec<Entity> {
    let mut out = Vec::new();
    let mut left = count;
    while left > 0 {
        let item = world.resource::<Defs>().new_item(kind, left);
        left -= item.stack_count.clamp(1, left);
        out.push(spawn_with_id(world, item));
    }
    out
}
