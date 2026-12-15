//! Containers made full (medkits): the stacks an item kind `starts_with`
//! (`items.ron`) are made and put inside it.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::Contents;
use crate::game::defs::Defs;
use crate::game::medical::{MedicineContents, Reagents};
use crate::game::spawn_with_id;
use crate::game::world::Item;

/// Put what `container`'s kind starts with inside it, after what it holds
/// already. Nothing for a kind that starts empty.
pub fn fill_kit(world: &mut World, container: Entity) {
    let Some(kind) = world.get::<Item>(container).map(|i| i.item_type_id) else {
        return;
    };
    let starts = world
        .resource::<Defs>()
        .item(kind)
        .map_or(Vec::new(), |d| d.starts_with.clone());
    if starts.is_empty() {
        return;
    }
    let mut held = world
        .get::<Contents>(container)
        .map_or(Vec::new(), |c| c.0.clone());
    for start in starts {
        let item = world.resource::<Defs>().new_item(start.item, start.count);
        let stack = spawn_with_id(world, item);
        if !start.fill.is_empty() {
            let mix = Reagents::of(&start.fill);
            world.entity_mut(stack).insert(MedicineContents(mix));
        }
        held.push(stack);
    }
    world.entity_mut(container).insert(Contents(held));
}
