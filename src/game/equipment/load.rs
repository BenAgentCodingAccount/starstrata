//! Encumbrance: what carried mass does to a character
//! (`docs/design/inventory-equipment.md`, decision 5). Mass is always
//! summed on demand from what they carry ([`carried_mass_g`]), never
//! cached, so it can't go stale and needs no saving.
//!
//! - Above the soft limit each step takes extra ticks
//!   ([`extra_step_ticks`], tiers in `encumbrance.ron`).
//! - A pick-up never takes the carried mass past the hard limit
//!   ([`mass_room`]): it takes as many of a stack as fit under it.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::carried::{contents, item_mass_g};
use super::carried_mass_g;
use crate::game::crafting::gear;
use crate::game::defs::{scaled, Defs, Stat};
use crate::game::world::Item;

/// Extra ticks each step of `who` takes for what they carry (0 up to the
/// soft limit, and for anyone without `Equipment`).
pub fn extra_step_ticks(world: &World, who: Entity) -> u16 {
    let mass = u32::try_from(carried_mass_g(world, who)).unwrap_or(u32::MAX);
    let ticks = world.resource::<Defs>().extra_step_ticks(mass);
    u16::try_from(ticks).unwrap_or(u16::MAX)
}

/// Grams `who` may still take on before the hard limit.
pub fn free_mass_g(world: &World, who: Entity) -> u64 {
    let hard = u64::from(world.resource::<Defs>().encumbrance.hard_g);
    hard.saturating_sub(carried_mass_g(world, who))
}

/// How many of `item`'s stack `who` could take on without passing the
/// hard limit. A stack goes unit by unit (the most that fit); an item
/// with something inside it goes whole or not at all. A massless kind
/// always fits.
pub fn mass_room(world: &World, who: Entity, item: Entity) -> u16 {
    let Some(&it) = world.get::<Item>(item) else {
        return 0;
    };
    let free = free_mass_g(world, who);
    if !contents(world, item).is_empty() {
        let fits = item_mass_g(world, item) <= free;
        return if fits { it.stack_count } else { 0 };
    }
    let unit = world
        .resource::<Defs>()
        .item(it.item_type_id)
        .map_or(0, |d| d.mass_g);
    let unit = scaled(unit, gear::variant_mult(world, it.variant, Stat::Mass));
    if unit == 0 {
        return it.stack_count;
    }
    let units = free / u64::from(unit);
    u16::try_from(units).unwrap_or(u16::MAX).min(it.stack_count)
}
