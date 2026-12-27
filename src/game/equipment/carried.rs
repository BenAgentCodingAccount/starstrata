//! Reading what a character carries, in the fixed carried order: the
//! active hand, the other hand, then the worn slots in [`EquipSlot`]
//! order, each item followed depth-first by what is inside it, in stored
//! order. Building costs, quick-store and the inventory list all use it.
//!
//! [`EquipSlot`]: super::EquipSlot

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::{Contents, Equipment, Location};
use crate::game::crafting::gear;
use crate::game::defs::{scaled, Defs, Stat};
use crate::game::world::{Item, PersistId};

/// One carried item: which, where, and how deep (0 in a slot, 1 inside a
/// worn container, ...).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Carried {
    /// The item entity.
    pub item: Entity,
    /// Where it is.
    pub at: Location,
    /// Containers it is inside.
    pub depth: u8,
}

/// What is inside `container`, in stored order (empty for a non-container
/// or an empty one).
pub fn contents(world: &World, container: Entity) -> &[Entity] {
    world
        .get::<Contents>(container)
        .map_or(&[], |c| c.0.as_slice())
}

/// Everything `who` carries, in carried order. Empty without `Equipment`.
pub fn carried(world: &World, who: Entity) -> Vec<Carried> {
    let mut out = Vec::new();
    if let Some(equipment) = world.get::<Equipment>(who) {
        for (slot, item) in equipment.filled() {
            push_tree(world, item, Location::Worn(slot), 0, &mut out);
        }
    }
    out
}

/// `item` at `at`, then what is inside it, depth-first.
fn push_tree(world: &World, item: Entity, at: Location, depth: u8, out: &mut Vec<Carried>) {
    out.push(Carried { item, at, depth });
    for &inner in contents(world, item) {
        push_tree(world, inner, Location::In(item), depth + 1, out);
    }
}

/// Where `who` carries `item`, if they do.
pub fn find(world: &World, who: Entity, item: Entity) -> Option<Carried> {
    carried(world, who).into_iter().find(|c| c.item == item)
}

/// The stack in `who`'s active hand, if any.
pub fn active_stack(world: &World, who: Entity) -> Option<Entity> {
    let hand = world.get::<Equipment>(who)?.active.slot();
    let mut held = carried(world, who).into_iter();
    held.find(|c| c.at == Location::Worn(hand)).map(|c| c.item)
}

/// The item `who` carries with `PersistId` `id`, if any.
pub fn find_by_id(world: &World, who: Entity, id: u64) -> Option<Carried> {
    carried(world, who)
        .into_iter()
        .find(|c| world.get::<PersistId>(c.item).is_some_and(|p| p.0 == id))
}

/// Whether `target` is `ancestor` or anywhere inside it.
pub fn is_within(world: &World, ancestor: Entity, target: Entity) -> bool {
    ancestor == target
        || contents(world, ancestor)
            .iter()
            .any(|&inner| is_within(world, inner, target))
}

/// Mass of `item` in grams: its stack's (per-unit mass times count) plus
/// everything inside it and loaded in it. An unknown kind weighs nothing.
pub fn item_mass_g(world: &World, item: Entity) -> u64 {
    let own = world.get::<Item>(item).map_or(0, |i| {
        let unit = world
            .resource::<Defs>()
            .item(i.item_type_id)
            .map_or(0, |d| d.mass_g);
        let unit = scaled(unit, gear::variant_mult(world, i.variant, Stat::Mass));
        u64::from(unit) * u64::from(i.stack_count)
    });
    own + crate::game::guns::ammo::loaded_mass_g(world, item)
        + contents(world, item)
            .iter()
            .map(|&inner| item_mass_g(world, inner))
            .sum::<u64>()
}

/// Mass of everything `who` carries, in grams: hands, worn and nested.
pub fn carried_mass_g(world: &World, who: Entity) -> u64 {
    world.get::<Equipment>(who).map_or(0, |e| {
        e.filled().map(|(_, item)| item_mass_g(world, item)).sum()
    })
}

/// Volume taken inside `container`, in millilitres: each item's per-unit
/// volume times its count (a container inside counts its own volume, not
/// what it holds).
pub fn used_ml(world: &World, container: Entity) -> u64 {
    let defs = world.resource::<Defs>();
    contents(world, container)
        .iter()
        .filter_map(|&inner| world.get::<Item>(inner))
        .map(|i| {
            let unit = defs.item(i.item_type_id).map_or(0, |d| d.volume_ml);
            u64::from(unit) * u64::from(i.stack_count)
        })
        .sum()
}

/// How many items of kind `kind` `who` carries, in all stacks.
pub fn count_kind(world: &World, who: Entity, kind: u16) -> u32 {
    carried(world, who)
        .iter()
        .filter_map(|c| world.get::<Item>(c.item))
        .filter(|i| i.item_type_id == kind)
        .map(|i| u32::from(i.stack_count))
        .sum()
}
