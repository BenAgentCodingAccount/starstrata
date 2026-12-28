//! The equipment rules: pure functions on `(world, who, ...)` that move
//! carried items, and items in the outside containers `who` can reach (a
//! box on the floor, a storage unit: [`super::outside`]). They work on any
//! entity with [`Equipment`] (the player, crew), and the player's commands
//! resolve through them (the item system). Each either does the whole
//! change or returns a [`Refusal`] and changes nothing.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::carried::{find, find_by_id};
use super::fit::room;
use super::load::mass_room;
use super::moves::{drop_dependents, lay_down, lift, put, Source};
use super::outside;
use super::place::Target;
use super::{EquipSlot, Equipment, Hand, ItemPlace, Location, Refusal};
use crate::game::defs::Defs;
use crate::game::medical::{cuts, gear::VisorOpen};
use crate::game::world::{Item, PersistId, Position};

/// The slot or container `to` names for `who`: a container must be one
/// they carry or one they can reach ([`outside::container_by_id`]).
fn resolve(world: &World, who: Entity, to: ItemPlace) -> Result<Target, Refusal> {
    match to {
        ItemPlace::Hand(hand) => Ok(Target::Slot(hand.slot())),
        ItemPlace::Slot(slot) => Ok(Target::Slot(slot)),
        ItemPlace::Container(id) => find_by_id(world, who, id)
            .map(|c| c.item)
            .or_else(|| outside::container_by_id(world, who, id))
            .map(Target::Container)
            .ok_or(Refusal::NoSuchItem),
    }
}

/// Where `item` is: carried by `who` (`true`), or inside an outside
/// container they can reach (`false`).
fn locate(world: &World, who: Entity, item: Entity) -> Option<(Location, bool)> {
    find(world, who, item)
        .map(|c| (c.at, true))
        .or_else(|| outside::find(world, who, item).map(|c| (c.at, false)))
}

/// The hand `target` is, if it is one.
fn hand_of(target: Target) -> Option<Hand> {
    [Hand::Left, Hand::Right]
        .into_iter()
        .find(|h| matches!(target, Target::Slot(slot) if slot == h.slot()))
}

/// Whether `target` is on `who`: a slot, or a container they carry.
fn carried_target(world: &World, who: Entity, target: Target) -> bool {
    match target {
        Target::Slot(_) => true,
        Target::Container(c) => find(world, who, c).is_some(),
    }
}

/// Where `who` stands: their feet, where dropped things go.
fn feet(world: &World, who: Entity) -> Option<Position> {
    world.get::<Position>(who).copied()
}

/// Whether emptying `slot` of `who` would drop something that depends on
/// it.
fn has_dependents(world: &World, who: Entity, slot: EquipSlot) -> bool {
    let (Some(equipment), defs) = (world.get::<Equipment>(who), world.resource::<Defs>()) else {
        return false;
    };
    EquipSlot::ALL
        .into_iter()
        .any(|s| defs.slot(s).requires == Some(slot) && equipment.get(s).is_some())
}

/// How many of `item`'s stack `who` could move to `to` (at least 1), or
/// why not. `item` is carried, or inside an outside container in reach;
/// taking it onto `who` from outside keeps them under the hard mass limit,
/// as a pick-up does. Changes nothing.
pub fn can_move(world: &World, who: Entity, item: Entity, to: ItemPlace) -> Result<u16, Refusal> {
    world.get::<Equipment>(who).ok_or(Refusal::NoEquipment)?;
    let (_, carried) = locate(world, who, item).ok_or(Refusal::NoSuchItem)?;
    let target = resolve(world, who, to)?;
    let fits = room(world, who, item, target)?;
    if carried || !carried_target(world, who, target) {
        return Ok(fits);
    }
    match mass_room(world, who, item) {
        0 => Err(Refusal::TooHeavy),
        n => Ok(fits.min(n)),
    }
}

/// Move up to `count` of `item`'s stack to `to`: equip, unequip into a
/// hand, store in a container or take out of one, carried or in reach
/// ([`can_move`] says which items and how many). Part of a
/// stack splits off as a new item; onto a stack of the same kind it
/// merges. Something sharp taken into a bare hand cuts it
/// ([`cuts::handled`]). Emptying a worn slot drops what depended on it at `who`'s feet
/// (the jumpsuit's ID, belt and pockets). Returns how many moved.
pub fn move_item(
    world: &mut World,
    who: Entity,
    item: Entity,
    count: u16,
    to: ItemPlace,
) -> Result<u16, Refusal> {
    if count == 0 {
        return Err(Refusal::ZeroCount);
    }
    let room = can_move(world, who, item, to)?;
    let target = resolve(world, who, to)?;
    let (at, _) = locate(world, who, item).ok_or(Refusal::NoSuchItem)?;
    let stack = world.get::<Item>(item).map_or(0, |i| i.stack_count);
    let take = count.min(stack).min(room);
    let vacates = match at {
        Location::Worn(slot) if take == stack => Some(slot),
        _ => None,
    };
    let dependents_at = match vacates {
        Some(slot) if has_dependents(world, who, slot) => {
            Some((slot, feet(world, who).ok_or(Refusal::NoPlace)?))
        }
        _ => None,
    };
    let kind = world.get::<Item>(item).map(|i| i.item_type_id);
    let part = lift(world, who, item, Source::Carried(at), take);
    put(world, who, part, target);
    if matches!(target, Target::Slot(EquipSlot::Head)) {
        // Every helmet goes on shut.
        world.entity_mut(who).remove::<VisorOpen>();
    }
    if let (Some(hand), Some(kind)) = (hand_of(target), kind) {
        cuts::handled(world, who, kind, hand);
    }
    if let Some((slot, feet)) = dependents_at {
        drop_dependents(world, who, slot, feet);
    }
    Ok(take)
}

/// Wear the carried `item` in `slot` (or hold it, for a hand).
pub fn equip(
    world: &mut World,
    who: Entity,
    item: Entity,
    slot: EquipSlot,
) -> Result<u16, Refusal> {
    move_item(world, who, item, u16::MAX, ItemPlace::Slot(slot))
}

/// Take what is in `slot` into a hand: the active one, else the other.
pub fn unequip(world: &mut World, who: Entity, slot: EquipSlot) -> Result<u16, Refusal> {
    let item = world
        .get::<Equipment>(who)
        .ok_or(Refusal::NoEquipment)?
        .get(slot)
        .ok_or(Refusal::NoSuchItem)?;
    take_out(world, who, item)
}

/// Put the carried `item` into the carried `container`.
pub fn store(world: &mut World, who: Entity, item: Entity, container: u64) -> Result<u16, Refusal> {
    move_item(world, who, item, u16::MAX, ItemPlace::Container(container))
}

/// Take the carried `item` into a hand: the active one, else the other.
pub fn take_out(world: &mut World, who: Entity, item: Entity) -> Result<u16, Refusal> {
    let active = world
        .get::<Equipment>(who)
        .ok_or(Refusal::NoEquipment)?
        .active;
    move_item(world, who, item, u16::MAX, ItemPlace::Hand(active))
        .or_else(|_| move_item(world, who, item, u16::MAX, ItemPlace::Hand(active.other())))
}

/// Make `who`'s other hand the active one.
pub fn swap_hands(world: &mut World, who: Entity) -> Result<Hand, Refusal> {
    let now = world.get::<Equipment>(who).map(|e| e.active);
    let to_left = now == Some(Hand::Right);
    let body = world.get::<crate::game::medical::Body>(who);
    if body.is_some_and(|b| !b.has_hand(to_left)) {
        return Err(Refusal::NoHand);
    }
    let mut equipment = world
        .get_mut::<Equipment>(who)
        .ok_or(Refusal::NoEquipment)?;
    let next = equipment.active.other();
    equipment.active = next;
    Ok(next)
}

/// Drop up to `count` of the carried `item`'s stack at `who`'s feet. A
/// whole stack keeps its entity (and `PersistId`) and a container keeps
/// its contents; part of a stack splits off as a new item. Returns the
/// dropped entity.
pub fn drop_item(
    world: &mut World,
    who: Entity,
    item: Entity,
    count: u16,
) -> Result<Entity, Refusal> {
    if count == 0 {
        return Err(Refusal::ZeroCount);
    }
    world.get::<Equipment>(who).ok_or(Refusal::NoEquipment)?;
    let at = find(world, who, item).ok_or(Refusal::NoSuchItem)?.at;
    let feet = feet(world, who).ok_or(Refusal::NoPlace)?;
    let stack = world.get::<Item>(item).map_or(0, |i| i.stack_count);
    let take = count.min(stack);
    let part = lift(world, who, item, Source::Carried(at), take);
    lay_down(world, part, feet);
    if let Location::Worn(slot) = at {
        if take == stack {
            drop_dependents(world, who, slot, feet);
        }
    }
    Ok(part)
}

/// Put `count` of the carried `item`'s stack down on the tile `at` (beside
/// `who`; the caller checks reach), as a drop does at their feet.
pub fn put_down(
    world: &mut World,
    who: Entity,
    item: Entity,
    count: u16,
    at: crate::game::world::Position,
) -> Result<Entity, Refusal> {
    world.get::<Equipment>(who).ok_or(Refusal::NoEquipment)?;
    let from = find(world, who, item).ok_or(Refusal::NoSuchItem)?.at;
    let stack = world.get::<Item>(item).map_or(0, |i| i.stack_count);
    let take = count.min(stack);
    let part = lift(world, who, item, Source::Carried(from), take);
    lay_down(world, part, at);
    if let (Location::Worn(slot), true) = (from, take == stack) {
        drop_dependents(world, who, slot, at);
    }
    Ok(part)
}

/// Where a pick-up goes, in order: the active hand, the other hand, then
/// every worn container, slot by slot and depth-first (tg's quick-store).
/// Containers held in a hand are not worn storage.
fn pickup_targets(world: &World, who: Entity) -> Vec<Target> {
    let Some(equipment) = world.get::<Equipment>(who) else {
        return Vec::new();
    };
    let hands = [equipment.active, equipment.active.other()];
    let mut targets: Vec<Target> = hands.iter().map(|h| Target::Slot(h.slot())).collect();
    let defs = world.resource::<Defs>();
    let is_container = |e: Entity| {
        world
            .get::<Item>(e)
            .and_then(|i| defs.item(i.item_type_id))
            .is_some_and(|d| d.storage.is_some())
    };
    let worn = super::carried::carried(world, who)
        .into_iter()
        .filter(|c| is_container(c.item) && !matches!(c.at, Location::Worn(s) if s.is_hand()));
    let mut in_hand: Vec<Entity> = hands
        .iter()
        .filter_map(|h| equipment.get(h.slot()))
        .collect();
    for c in worn {
        // Skip containers inside a held one.
        if let Location::In(parent) = c.at {
            if in_hand.contains(&parent) {
                in_hand.push(c.item);
                continue;
            }
        }
        targets.push(Target::Container(c.item));
    }
    targets
}

/// How many of the ground `item`'s stack a pick-up by `who` would take:
/// what the hands and worn storage have room for, and no more than keeps
/// them under the hard mass limit ([`mass_room`]).
pub fn pickup_room(world: &World, who: Entity, item: Entity) -> u16 {
    space_room(world, who, item).min(mass_room(world, who, item))
}

/// How many of the ground `item`'s stack the hands and worn storage of
/// `who` have room for, whatever it weighs.
fn space_room(world: &World, who: Entity, item: Entity) -> u16 {
    let Some(stack) = world.get::<Item>(item).map(|i| i.stack_count) else {
        return 0;
    };
    let total: u32 = pickup_targets(world, who)
        .into_iter()
        .filter_map(|t| room(world, who, item, t).ok())
        .map(u32::from)
        .sum();
    u16::try_from(total).unwrap_or(u16::MAX).min(stack)
}

/// The first place a pick-up of `item`, loose or out of a container, would
/// put some of it; `None` with no room for any, or when it is too heavy.
pub fn pickup_place(world: &World, who: Entity, item: Entity) -> Option<ItemPlace> {
    if mass_room(world, who, item) == 0 {
        return None;
    }
    let first = pickup_targets(world, who)
        .into_iter()
        .find(|&to| room(world, who, item, to).is_ok_and(|n| n > 0))?;
    match first {
        Target::Slot(slot) => Some(ItemPlace::Slot(slot)),
        Target::Container(c) => Some(ItemPlace::Container(world.get::<PersistId>(c)?.0)),
    }
}

/// Whether `container` takes at least one of `who`'s `item`, however far
/// away it is.
pub fn fits_in(world: &World, who: Entity, item: Entity, container: Entity) -> bool {
    room(world, who, item, Target::Container(container)).is_ok_and(|n| n > 0)
}

/// Pick up to `count` of the ground `item`'s stack: into the active hand,
/// the other hand, then quick-store into worn containers, filling each in
/// turn. A whole stack keeps its entity (and `PersistId`); reach is the
/// caller's to check. It never takes the carried mass past the hard limit:
/// of a stack it takes the most that fit under it, and with room for none
/// it is refused as [`Refusal::TooHeavy`]. Something sharp cuts the bare
/// hand that takes it. Returns how many were taken.
pub fn pick_up(world: &mut World, who: Entity, item: Entity, count: u16) -> Result<u16, Refusal> {
    pick_up_to(world, who, item, count, |_| true)
}

/// [`pick_up`], into the hands alone.
pub(super) fn pick_up_in_hand(
    world: &mut World,
    who: Entity,
    item: Entity,
    count: u16,
) -> Result<u16, Refusal> {
    pick_up_to(world, who, item, count, |to| hand_of(to).is_some())
}

/// [`pick_up`], into those places that `may` allows.
fn pick_up_to(
    world: &mut World,
    who: Entity,
    item: Entity,
    count: u16,
    may: impl Fn(Target) -> bool,
) -> Result<u16, Refusal> {
    if count == 0 {
        return Err(Refusal::ZeroCount);
    }
    world.get::<Equipment>(who).ok_or(Refusal::NoEquipment)?;
    if world.get::<Position>(item).is_none() || world.get::<Item>(item).is_none() {
        return Err(Refusal::NoSuchItem);
    }
    let mass_room = mass_room(world, who, item);
    if mass_room == 0 {
        let fits_otherwise = space_room(world, who, item) > 0;
        return Err(if fits_otherwise {
            Refusal::TooHeavy
        } else {
            Refusal::NoRoom
        });
    }
    let count = count.min(mass_room);
    let kind = world.get::<Item>(item).map(|i| i.item_type_id);
    let mut hand = None;
    let mut taken = 0u16;
    let places = pickup_targets(world, who);
    for target in places.into_iter().filter(|&t| may(t)) {
        let left = count - taken;
        if left == 0 || world.get::<Position>(item).is_none() {
            break;
        }
        let Ok(room) = room(world, who, item, target) else {
            continue;
        };
        let stack = world.get::<Item>(item).map_or(0, |i| i.stack_count);
        let take = left.min(stack).min(room);
        let part = lift(world, who, item, Source::Ground, take);
        put(world, who, part, target);
        hand = hand.or(hand_of(target));
        taken += take;
    }
    if taken == 0 {
        return Err(Refusal::NoRoom);
    }
    // What went straight into a bag passed through the active hand.
    let active = world.get::<Equipment>(who).map(|e| e.active);
    if let (Some(hand), Some(kind)) = (hand.or(active), kind) {
        cuts::handled(world, who, kind, hand);
    }
    Ok(taken)
}
