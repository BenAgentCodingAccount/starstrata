//! What things are worth, in credits: `value` in `items.ron`. Raiders go by
//! it ([`crate::game::raid`]).

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::defs::Defs;
use crate::game::grid::Grids;
use crate::game::view::owned_counts;
use crate::game::world::Item;

/// What the stack `item` is worth, not counting what is inside it.
pub fn stack_worth(world: &World, item: Entity) -> u64 {
    let Some(item) = world.get::<Item>(item) else {
        return 0;
    };
    let def = world.resource::<Defs>().item(item.item_type_id);
    def.map_or(0, |d| u64::from(d.value) * u64::from(item.stack_count))
}

/// What everything the player owns is worth.
pub fn wealth(world: &World, grids: &Grids) -> u64 {
    let counts = owned_counts(world, grids);
    let of = |id: u16| counts.get(&id).copied().unwrap_or(0);
    let items = world.resource::<Defs>().items.iter();
    items
        .map(|d| u64::from(d.value) * u64::from(of(d.id)))
        .sum()
}
