//! What someone does with a thing once they have it: eat it, put it on, or
//! treat themself with it.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::defs::Defs;
use crate::game::equipment::{EquipSlot, Equipment, ItemPlace};
use crate::game::medical::{treatment, BodyPart};
use crate::game::world::{Item, PersistId, PlayerCommand};

/// What a kind of item is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemUse {
    Eat,
    Wear,
    /// Medicine, or a dressing, for themself.
    Take,
}

/// What an item of kind `kind` is for, if for any of these. A gun is for
/// the hand, whatever strap it has.
pub fn use_of(defs: &Defs, kind: u16) -> Option<ItemUse> {
    let def = defs.item(kind)?;
    let drug = def.medicine.as_ref();
    let taken = drug.is_some_and(|m| m.kind != crate::game::defs::MedicineKind::Bottle);
    if def.food.is_some() {
        Some(ItemUse::Eat)
    } else if taken || def.wound_care.is_some() {
        Some(ItemUse::Take)
    } else {
        (!def.slots.is_empty() && def.gun.is_none()).then_some(ItemUse::Wear)
    }
}

/// The commands by which `who`, once they have `item`, uses it; `None` when
/// it would do nothing for them as they are.
pub(crate) fn commands(world: &World, who: Entity, item: Entity) -> Option<Vec<PlayerCommand>> {
    let kind = world.get::<Item>(item)?.item_type_id;
    let id = world.get::<PersistId>(item)?.0;
    if use_of(world.resource(), kind)? == ItemUse::Wear {
        return wear(world, who, kind, id);
    }
    let part = BodyPart::Chest;
    treatment::useful(world, who, item, part).ok()?;
    let patient = None;
    Some(vec![PlayerCommand::Treat {
        item: id,
        part,
        patient,
    }])
}

/// Put it where it goes, on a free place first; else what is worn there
/// goes on the floor, unless other things hang on that.
fn wear(world: &World, who: Entity, kind: u16, id: u64) -> Option<Vec<PlayerCommand>> {
    let defs = world.resource::<Defs>();
    let equipment = world.get::<Equipment>(who)?;
    let slots = &defs.item(kind)?.slots;
    let there = |slot: EquipSlot| {
        defs.slot(slot)
            .requires
            .is_none_or(|r| equipment.get(r).is_some())
    };
    let hangs = |on: EquipSlot| {
        let mut all = EquipSlot::ALL.into_iter();
        all.any(|s| defs.slot(s).requires == Some(on) && equipment.get(s).is_some())
    };
    let count = u16::MAX;
    let put_on = |slot| PlayerCommand::MoveItem {
        item: id,
        count,
        to: ItemPlace::Slot(slot),
    };
    let mut slots = slots.iter().copied().filter(|&s| there(s));
    let free = slots.clone().find(|&s| equipment.get(s).is_none());
    if let Some(slot) = free {
        return Some(vec![put_on(slot)]);
    }
    let slot = slots.find(|&s| !hangs(s))?;
    let old = world.get::<PersistId>(equipment.get(slot)?)?.0;
    // It is on already.
    if old == id {
        return None;
    }
    Some(vec![PlayerCommand::Drop { item: old, count }, put_on(slot)])
}
