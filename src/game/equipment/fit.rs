//! Whether an item may go to a target, and how many of its stack fit
//! there ([`room`]). Size checks use one item's volume against a slot's
//! `max_volume_ml` or a container's `max_item_ml`; a container's capacity
//! counts the whole stack (`docs/design/inventory-equipment.md`).

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::carried::{contents, is_within, used_ml};
use super::outside::storage_def;
use super::place::Target;
use super::{EquipSlot, Equipment, Hand, Refusal};
use crate::game::defs::{Defs, ItemDef};
use crate::game::medical::Body;
use crate::game::world::Item;

/// The item's component and its kind's definition.
fn item_and_def(world: &World, item: Entity) -> Result<(Item, &ItemDef), Refusal> {
    let it = *world.get::<Item>(item).ok_or(Refusal::NoSuchItem)?;
    let def = world
        .resource::<Defs>()
        .item(it.item_type_id)
        .ok_or(Refusal::DoesNotFit)?;
    Ok((it, def))
}

/// How many of `item`'s stack may go to `target` of `who` (at least 1),
/// or why none may. Checks the slot's rules or the container's, and that
/// a container never goes inside itself. Changes nothing.
pub(crate) fn room(
    world: &World,
    who: Entity,
    item: Entity,
    target: Target,
) -> Result<u16, Refusal> {
    let (it, def) = item_and_def(world, item)?;
    match target {
        Target::Slot(slot) => slot_room(world, who, item, it, def, slot),
        Target::Container(container) => container_room(world, item, it, def, container, 0),
    }
}

/// How many of `item`'s stack the container `container` (a storage unit)
/// would take with `incoming_ml` more already on its way there, by its
/// rules and the volume left; 0 for none. Nobody's reach counts: a
/// hauler's job looks ahead ([`crate::game::storage::stockpile`]).
pub(crate) fn room_ahead(world: &World, item: Entity, container: Entity, incoming_ml: u64) -> u16 {
    item_and_def(world, item)
        .and_then(|(it, def)| container_room(world, item, it, def, container, incoming_ml))
        .unwrap_or(0)
}

/// [`room`] in a slot: its required slot worn (by something else), the
/// item fits it, and it is empty or holds a stack of the same kind with
/// room.
fn slot_room(
    world: &World,
    who: Entity,
    item: Entity,
    it: Item,
    def: &ItemDef,
    slot: EquipSlot,
) -> Result<u16, Refusal> {
    let equipment = world.get::<Equipment>(who).ok_or(Refusal::NoEquipment)?;
    let hand = [Hand::Left, Hand::Right]
        .into_iter()
        .find(|h| h.slot() == slot);
    if let (Some(hand), Some(body)) = (hand, world.get::<Body>(who)) {
        if !body.has_hand(hand == Hand::Left) {
            return Err(Refusal::NoHand);
        }
    }
    let defs = world.resource::<Defs>();
    let other = |s: EquipSlot| equipment.get(s).filter(|&e| e != item);
    if let Some(need) = defs.slot(slot).requires {
        if other(need).is_none() {
            return Err(Refusal::Needs(need));
        }
    }
    let suit = other(EquipSlot::OuterSuit)
        .and_then(|e| world.get::<Item>(e))
        .and_then(|s| defs.item(s.item_type_id));
    if !defs.fits_slot(def, slot, suit) {
        return Err(Refusal::DoesNotFit);
    }
    match equipment.get(slot) {
        None => Ok(it.max_stack.max(1)),
        Some(held) if held == item => Err(Refusal::AlreadyThere),
        Some(held) => stack_room(world, held, it).ok_or(Refusal::SlotTaken),
    }
}

/// Room left on the stack `held` for more of `it`, if it is the same thing
/// and not full.
fn stack_room(world: &World, held: Entity, it: Item) -> Option<u16> {
    let held = world.get::<Item>(held)?;
    let room = held.space_remaining();
    (held.is_same(&it) && room > 0).then_some(room)
}

/// [`room`] in a container (an item, or a storage unit): it is one, it is
/// not the item or inside it, it takes the item's size and tags, and has
/// volume left once `incoming_ml` more is in.
fn container_room(
    world: &World,
    item: Entity,
    it: Item,
    def: &ItemDef,
    container: Entity,
    incoming_ml: u64,
) -> Result<u16, Refusal> {
    let storage = storage_def(world, container).ok_or(Refusal::NotAContainer)?;
    if is_within(world, item, container) {
        return Err(Refusal::IntoItself);
    }
    if contents(world, container).contains(&item) {
        return Err(Refusal::AlreadyThere);
    }
    if def.volume_ml > storage.max_item_ml {
        return Err(Refusal::TooBig);
    }
    if !def.has_any_tag(&storage.allows) {
        return Err(Refusal::NotAllowed);
    }
    let used = used_ml(world, container) + incoming_ml;
    let free = u64::from(storage.capacity_ml).saturating_sub(used);
    let units = free / u64::from(def.volume_ml.max(1));
    match u16::try_from(units).unwrap_or(u16::MAX).min(it.stack_count) {
        0 => Err(Refusal::Full),
        n => Ok(n),
    }
}
