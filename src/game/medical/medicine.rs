//! Medicine items at work (`docs/design/medical.md`, decision 12): taking
//! a pill, a syringe or a medipen yourself, and moving reagents between
//! bottles and syringes. Each kind's reagents are in `items.ron`
//! (`medicine`); a bottle or syringe that has been filled or emptied keeps
//! what it holds in [`MedicineContents`].

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use super::{Body, Reagents};
use crate::game::defs::{Defs, MedicineDef, MedicineKind};
use crate::game::equipment::stock::use_one;
use crate::game::world::Item;

/// What a bottle or syringe holds now. One without holds what its kind
/// is made with.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MedicineContents(pub Reagents);

/// Why medicine can't be taken or moved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MedicineRefusal {
    /// It isn't medicine of that sort.
    NotMedicine,
    /// There is nothing in it.
    Empty,
    /// There is no room in what it would go into.
    Full,
    /// The taker has no body, or is dead.
    NoBody,
    /// It isn't carried.
    NotCarried,
    /// Nothing about the patient needs it (wound care on no wound).
    NotNeeded,
    /// The patient isn't within reach.
    OutOfReach,
}

/// `item`'s medicine definition, if it is medicine.
pub fn medicine_def(world: &World, item: Entity) -> Option<&MedicineDef> {
    let kind = world.get::<Item>(item)?.item_type_id;
    world.resource::<Defs>().item(kind)?.medicine.as_ref()
}

/// What `item` holds now, if it is medicine (one of a pill stack).
pub fn contents(world: &World, item: Entity) -> Option<Reagents> {
    let def = medicine_def(world, item)?;
    let kept = world
        .get::<MedicineContents>(item)
        .filter(|_| def.refillable());
    Some(kept.map_or_else(|| def.made_with(), |c| c.0))
}

fn set_contents(world: &mut World, item: Entity, mix: Reagents) {
    world.entity_mut(item).insert(MedicineContents(mix));
}

/// `who` gives `patient` (themself, or another) the medicine `item` they
/// carry: a pill goes to the stomach and one of the stack is used up; a
/// syringe empties into the blood; a medipen injects and is used up.
/// Bottles aren't taken.
pub fn take(
    world: &mut World,
    who: Entity,
    patient: Entity,
    item: Entity,
) -> Result<(), MedicineRefusal> {
    let def = medicine_def(world, item).ok_or(MedicineRefusal::NotMedicine)?;
    let kind = def.kind;
    let mix = contents(world, item).ok_or(MedicineRefusal::NotMedicine)?;
    if kind == MedicineKind::Bottle {
        return Err(MedicineRefusal::NotMedicine);
    }
    if mix.is_empty() {
        return Err(MedicineRefusal::Empty);
    }
    let mut body = world
        .get::<Body>(patient)
        .filter(|b| !b.dead)
        .cloned()
        .ok_or(MedicineRefusal::NoBody)?;
    match kind {
        MedicineKind::Pill => body.stomach.add_all(&mix),
        _ => body.reagents.add_all(&mix),
    }
    match kind {
        MedicineKind::Syringe => set_contents(world, item, Reagents::default()),
        _ => use_one(world, who, item).map_err(|_| MedicineRefusal::NotCarried)?,
    }
    world.entity_mut(patient).insert(body);
    Ok(())
}

/// Move as much as fits from bottle or syringe `from` into bottle or
/// syringe `to`; returns how much moved (hundredths of a unit).
pub fn transfer(world: &mut World, from: Entity, to: Entity) -> Result<u32, MedicineRefusal> {
    draw(world, from, to, u32::MAX)
}

/// [`transfer`], no more than `most`.
pub fn draw(
    world: &mut World,
    from: Entity,
    to: Entity,
    most: u32,
) -> Result<u32, MedicineRefusal> {
    let refillable = |e| medicine_def(world, e).is_some_and(|d| d.refillable());
    if from == to || !refillable(from) || !refillable(to) {
        return Err(MedicineRefusal::NotMedicine);
    }
    let capacity = medicine_def(world, to).map_or(0, |d| d.capacity);
    let (mut source, mut target) = (
        contents(world, from).unwrap_or_default(),
        contents(world, to).unwrap_or_default(),
    );
    if source.is_empty() {
        return Err(MedicineRefusal::Empty);
    }
    let room = capacity.saturating_sub(target.total());
    if room == 0 {
        return Err(MedicineRefusal::Full);
    }
    let moved = source.take(room.min(most));
    target.add_all(&moved);
    set_contents(world, from, source);
    set_contents(world, to, target);
    Ok(moved.total())
}
