//! Treating takes time (`docs/design/medical.md`, decision 16): giving
//! medicine, feeding (yourself too: eating) or putting on wound care is a timed action, longer on
//! yourself, that moving (or the patient moving) or going down breaks.
//! The times are in `items.ron` (`ticks`) and `medical.ron`
//! (`self_treat_permille`).

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use super::hunger::food_def;
use super::medicine::{self, medicine_def, MedicineRefusal};
use super::{wound_care, Body, BodyPart};
use crate::game::activity::other::{ate, treated};
use crate::game::defs::{Defs, MedicineKind, WoundCareDef};
use crate::game::equipment::carried::find_by_id;
use crate::game::equipment::outside;
use crate::game::equipment::stock::use_one;
use crate::game::read;
use crate::game::skills::{self, practise, Amount, Work};
use crate::game::world::{Item, PersistId, Position};

/// A treatment under way, on the one giving it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Treating {
    /// The carried item used, by `PersistId`; the treater themself for a
    /// step of an operation ([`hold_still`]).
    pub item: u64,
    /// Who is treated, by `PersistId` (the treater themself, or someone
    /// within reach).
    pub patient: u64,
    /// The body part aimed at.
    pub part: BodyPart,
    /// Ticks still to go.
    pub left: u16,
    /// Ticks it takes altogether.
    pub total: u16,
    /// Where the treater stood when it began.
    pub at: Position,
    /// Where the patient lay when it began.
    pub patient_at: Position,
}

fn wound_care_def(world: &World, item: Entity) -> Option<&WoundCareDef> {
    let kind = world.get::<Item>(item)?.item_type_id;
    world.resource::<Defs>().item(kind)?.wound_care.as_ref()
}

/// The ticks treating `patient` with `item` takes for `who`: the item's
/// time by how well they treat ([`skills::rate`]: the possessed, twice as
/// fast), longer on yourself (but for eating).
fn ticks(world: &World, who: Entity, patient: Entity, item: Entity) -> Option<u16> {
    if let Some(food) = food_def(world, item) {
        return Some(food.ticks);
    }
    let base = medicine_def(world, item)
        .map(|m| m.ticks)
        .or_else(|| wound_care_def(world, item).map(|w| w.ticks))?;
    let permille = match who == patient {
        true => world.resource::<Defs>().medical.self_treat_permille,
        false => 1000,
    };
    let rate = skills::rate(world, who, Work::Treat).max(1);
    let ticks = u64::from(base) * u64::from(permille) / 10 / u64::from(rate);
    Some(ticks.clamp(1, u16::MAX.into()) as u16)
}

/// Whether `item` would do anything for `patient` now.
pub(crate) fn useful(
    world: &World,
    patient: Entity,
    item: Entity,
    part: BodyPart,
) -> Result<(), MedicineRefusal> {
    let body = world
        .get::<Body>(patient)
        .filter(|b| !b.dead)
        .ok_or(MedicineRefusal::NoBody)?;
    if food_def(world, item).is_some() {
        let full_below = world.resource::<Defs>().medical.hunger.full_below;
        let binge = crate::game::mood::breakdown::is_broken(world, patient);
        let room = body.hunger >= full_below || binge;
        return room.then_some(()).ok_or(MedicineRefusal::NotNeeded);
    }
    if let Some(care) = wound_care_def(world, item) {
        return wound_care::part_for(care, body, part)
            .map(|_| ())
            .ok_or(MedicineRefusal::NotNeeded);
    }
    let def = medicine_def(world, item).ok_or(MedicineRefusal::NotMedicine)?;
    if def.kind == MedicineKind::Bottle {
        return Err(MedicineRefusal::NotMedicine);
    }
    match medicine::contents(world, item) {
        Some(mix) if !mix.is_empty() => Ok(()),
        _ => Err(MedicineRefusal::Empty),
    }
}

/// `who` starts treating `patient` (a `PersistId`; themself when `None`)
/// with the carried item `item_id`, aimed at `part`; an item that takes no
/// time works at once. Another patient must be within reach. Replaces any
/// treatment under way.
pub fn start(
    world: &mut World,
    who: Entity,
    item_id: u64,
    part: BodyPart,
    patient: Option<u64>,
) -> Result<(), MedicineRefusal> {
    let item = find_by_id(world, who, item_id)
        .map(|c| c.item)
        .ok_or(MedicineRefusal::NotCarried)?;
    let patient = match patient {
        None => who,
        Some(id) => patient_entity(world, who, id).ok_or(MedicineRefusal::OutOfReach)?,
    };
    useful(world, patient, item, part)?;
    let total = ticks(world, who, patient, item).ok_or(MedicineRefusal::NotMedicine)?;
    world.entity_mut(who).remove::<Treating>();
    if total == 0 {
        return finish(world, who, patient, item, part);
    }
    let (Some(&at), Some(&patient_at), Some(&patient_id)) = (
        world.get::<Position>(who),
        world.get::<Position>(patient),
        world.get::<PersistId>(patient),
    ) else {
        return Err(MedicineRefusal::NoBody);
    };
    world.entity_mut(who).insert(Treating {
        item: item_id,
        patient: patient_id.0,
        part,
        left: total,
        total,
        at,
        patient_at,
    });
    Ok(())
}

/// `who` is busy with `patient` for `ticks`, with nothing used up at the end
/// of it: a step of an operation. False when one of them is nowhere.
pub(crate) fn hold_still(world: &mut World, who: Entity, patient: Entity, ticks: u16) -> bool {
    let (Some(&at), Some(&patient_at), Some(&patient_id), Some(&me)) = (
        world.get::<Position>(who),
        world.get::<Position>(patient),
        world.get::<PersistId>(patient),
        world.get::<PersistId>(who),
    ) else {
        return false;
    };
    world.entity_mut(who).insert(Treating {
        item: me.0,
        patient: patient_id.0,
        part: BodyPart::Chest,
        left: ticks,
        total: ticks,
        at,
        patient_at,
    });
    true
}

/// One tick of the treatments `under_way` (`(treater's PersistId,
/// treater, treatment)`, in any order; worked in `PersistId` order):
/// broken off if the treater or patient moved, the treater went down, or
/// the item is gone; done when its time is up.
pub fn progress(
    world: &mut World,
    mut under_way: Vec<(u64, Entity, Treating)>,
    is_down: impl Fn(&World, Entity) -> bool,
) {
    under_way.sort_unstable_by_key(|(id, ..)| *id);
    for (_, who, mut t) in under_way {
        let patient = patient_entity(world, who, t.patient);
        let steps_only = world.get::<PersistId>(who).is_some_and(|p| p.0 == t.item);
        let item = match steps_only {
            true => Some(who),
            false => find_by_id(world, who, t.item).map(|c| c.item),
        };
        let kept = |e: Option<Entity>, at: Position| {
            e.and_then(|e| world.get::<Position>(e)).copied() == Some(at)
        };
        let ok = kept(Some(who), t.at) && kept(patient, t.patient_at) && !is_down(world, who);
        let (Some(patient), Some(item), true) = (patient, item, ok) else {
            world.entity_mut(who).remove::<Treating>();
            continue;
        };
        t.left -= 1;
        if t.left > 0 {
            world.entity_mut(who).insert(t);
            continue;
        }
        world.entity_mut(who).remove::<Treating>();
        if !steps_only {
            let _ = finish(world, who, patient, item, t.part);
        }
    }
}

/// Whether someone else is treating `who`, who then holds still for it.
pub fn is_treated(world: &World, who: Entity) -> bool {
    let Some(id) = world.get::<PersistId>(who).map(|p| p.0) else {
        return false;
    };
    read::with::<Treating>(world).any(|(e, t)| t.patient == id && e.id() != who)
}

/// The patient `id` for `who`: themself, or someone with a body within
/// their reach.
fn patient_entity(world: &World, who: Entity, id: u64) -> Option<Entity> {
    if world.get::<PersistId>(who)?.0 == id {
        return Some(who);
    }
    let (found, _) =
        read::with::<Body>(world).find(|(e, _)| e.get::<PersistId>().is_some_and(|p| p.0 == id))?;
    let at = found.get::<Position>()?;
    outside::in_reach(world, who, at).then_some(found.id())
}

/// The treatment's effect: medicine taken, or wound care put on (one of
/// the stack used up).
fn finish(
    world: &mut World,
    who: Entity,
    patient: Entity,
    item: Entity,
    part: BodyPart,
) -> Result<(), MedicineRefusal> {
    let kind = world.get::<Item>(item).map_or(0, |i| i.item_type_id);
    let name = world.resource::<Defs>().item_name(kind).to_string();
    if let Some(food) = food_def(world, item).cloned() {
        let def = world.resource::<Defs>().medical.clone();
        use_one(world, who, item).map_err(|_| MedicineRefusal::NotCarried)?;
        if let Some(mut body) = world.get_mut::<Body>(patient) {
            body.eat(&def, &food);
        }
        crate::game::mood::ate(world, patient, &food);
        ate(world, who, patient, &name);
        return Ok(());
    }
    let Some(care) = wound_care_def(world, item).cloned() else {
        medicine::take(world, who, patient, item)?;
        treated(world, who, patient, &name, None);
        practise(world, who, Work::Treat, Amount::Done);
        return Ok(());
    };
    let mut body = world
        .get::<Body>(patient)
        .filter(|b| !b.dead)
        .cloned()
        .ok_or(MedicineRefusal::NoBody)?;
    let part = wound_care::part_for(&care, &body, part).ok_or(MedicineRefusal::NotNeeded)?;
    use_one(world, who, item).map_err(|_| MedicineRefusal::NotCarried)?;
    let medical = &world.resource::<Defs>().medical;
    wound_care::apply(medical, &care, &mut body, part);
    world.entity_mut(patient).insert(body);
    let part = &world.resource::<Defs>().medical.part(part).name;
    let part = part.clone();
    treated(world, who, patient, &name, Some(&part));
    practise(world, who, Work::Treat, Amount::Done);
    Ok(())
}
