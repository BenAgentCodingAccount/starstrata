//! What things are worth, in credits: `value` in `items.ron`. Raiders go by
//! it ([`crate::game::raid`]).

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::crafting::grade::grade_of;
use crate::game::crafting::{ItemVariants, Ware};
use crate::game::defs::Defs;
use crate::game::grid::Grids;
use crate::game::view::owned_wares;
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
    let (defs, variants) = (world.resource::<Defs>(), world.resource::<ItemVariants>());
    let worth = |ware: Ware| {
        let value = defs.item(ware.item).map_or(0, |d| d.value);
        u64::from(defs.crafting.worth(value, grade_of(variants, ware.variant)))
    };
    let all = owned_wares(world, grids).into_iter();
    all.map(|(ware, n)| worth(ware) * u64::from(n)).sum()
}
