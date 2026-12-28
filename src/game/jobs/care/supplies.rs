//! What a remedy takes, and whether someone has it on them or can fetch it.
//! What lies in a medkit is fetched with the medkit.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::super::bodies::on_bodies;
use super::super::stacks::nearest_item;
use super::super::{can_take_job, in_hazard, JobKind, Load};
use super::ordered::is_surgeon;
use super::Remedy;
use crate::game::defs::{Defs, MedicineKind, ReagentDef};
use crate::game::equipment::carried;
use crate::game::equipment::rules::pickup_room;
use crate::game::grid::Grids;
use crate::game::medical::surgery::{open_on, steps};
use crate::game::medical::{iv, medicine, orders, BloodType, Body, IvLine, Organ, SurgeryStep};
use crate::game::persist_index::by_id;
use crate::game::read;
use crate::game::skills::{may_take, Work};
use crate::game::world::{Item, PersistId, Position};

/// Dressings brought at once: a bad wound takes more than one, and it is
/// seldom the only one.
const DRESSINGS: u16 = 3;

/// One thing a remedy takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Need {
    /// An item used up on them: a dressing, a pill, a medipen, food.
    Use(Remedy),
    /// A syringe holding something for this organ.
    Dose(Organ),
    /// An empty syringe.
    Syringe,
    /// A bottle of something for this organ.
    Bottle(Organ),
    /// Blood this type can take, or something the body makes blood from.
    Blood(BloodType),
    /// An organ or limb that fits there.
    Organ(Organ),
    /// Just this item, by `PersistId`.
    Chosen(u64),
    /// Something holding a tool for each of these steps.
    Tools(Vec<SurgeryStep>),
}

/// How `who` stands for a remedy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Supply {
    /// They have all it takes on them.
    Ready,
    /// This is to be fetched (first).
    Fetch(Load),
}

/// What `remedy` takes for `patient`, given what `who` has.
fn needs(world: &World, who: Entity, patient: Entity, remedy: Remedy) -> Vec<Need> {
    match remedy {
        Remedy::HealOrgan(organ) => {
            if carries(world, who, &Need::Dose(organ)).is_some() {
                return vec![Need::Dose(organ)];
            }
            vec![Need::Syringe, Need::Bottle(organ)]
        }
        Remedy::Transfuse => {
            let blood = world.get::<Body>(patient).map(|b| b.blood_type);
            blood.map(Need::Blood).into_iter().collect()
        }
        Remedy::Operate(kind, organ) | Remedy::Ordered(kind, organ) => {
            let mut all = steps(&world.resource::<Defs>().surgery, kind, organ);
            all.retain(|&s| s != SurgeryStep::Implant);
            let mut out = vec![Need::Tools(all)];
            let done = open_on(world, patient).map_or(0, |o| usize::from(o.done));
            let surgery = &world.resource::<Defs>().surgery;
            let left = &steps(surgery, kind, organ)[done..];
            if left.contains(&SurgeryStep::Implant) {
                out.insert(0, part_for(world, patient, organ));
            }
            out
        }
        _ => vec![Need::Use(remedy)],
    }
}

/// What goes into `organ` of `patient`: what was chosen, or anything that
/// fits if nothing was or it is gone.
pub(super) fn part_for(world: &World, patient: Entity, organ: Organ) -> Need {
    let chosen = orders::chosen(world, patient, organ);
    match chosen.filter(|&id| by_id(world, id).is_some()) {
        Some(id) => Need::Chosen(id),
        None => Need::Organ(organ),
    }
}

/// Whether `who` has what `remedy` takes for `patient`, or where the first
/// thing missing is; `None` when they can't get it, or don't do such work.
pub(super) fn supply(
    world: &World,
    grids: &Grids,
    who: Entity,
    patient: Entity,
    remedy: Remedy,
) -> Option<Supply> {
    if !can_give(world, who, patient, remedy) {
        return None;
    }
    let here = *world.get::<Position>(who)?;
    let mut fetch = None;
    for need in needs(world, who, patient, remedy) {
        if carries(world, who, &need).is_some() {
            continue;
        }
        // Nothing is fetched unless all of it can be.
        let (source, item) = nearest_item(world, grids, |e| holds(world, e, &need), here)?;
        let room = pickup_room(world, who, by_id(world, item)?) > 0;
        if !room || in_hazard(world, grids, who, here, source) {
            return None;
        }
        let count = match remedy {
            Remedy::Dress(_) | Remedy::StopBleeding => DRESSINGS,
            _ => 1,
        };
        fetch = fetch.or(Some(Load {
            source,
            item,
            count,
        }));
    }
    Some(fetch.map_or(Supply::Ready, Supply::Fetch))
}

fn can_give(world: &World, who: Entity, patient: Entity, remedy: Remedy) -> bool {
    let operates = remedy.operation().is_some();
    let by_another = operates || remedy == Remedy::Transfuse;
    !(by_another && who == patient)
        && (!operates || may_take(world, who, Work::Surgery))
        && (!matches!(remedy, Remedy::Ordered(..)) || is_surgeon(world, who))
}

/// The last resort: the first thing `remedy` takes that `who` has not and
/// that lies nowhere, taken off one of the dead.
pub(super) fn off_the_dead(
    world: &World,
    grids: &Grids,
    who: Entity,
    patient: Entity,
    remedy: Remedy,
) -> Option<JobKind> {
    if !can_give(world, who, patient, remedy) {
        return None;
    }
    let here = *world.get::<Position>(who)?;
    let is_nowhere = |need: &Need| {
        carries(world, who, need).is_none()
            && nearest_item(world, grids, |e| holds(world, e, need), here).is_none()
    };
    let need = needs(world, who, patient, remedy);
    let need = need.into_iter().find(is_nowhere)?;
    let job = on_bodies(world, grids, |item| holds(world, item, &need))?;
    can_take_job(world, grids, who, &job).then_some(job)
}

/// Something `who` has on them that is what `need` says.
pub(super) fn carries(world: &World, who: Entity, need: &Need) -> Option<Entity> {
    let all = carried::carried(world, who).into_iter();
    all.map(|c| c.item).find(|&i| is(world, i, need))
}

/// Whether `item` is what `need` says, or a medkit with one in it.
fn holds(world: &World, item: Entity, need: &Need) -> bool {
    is(world, item, need) || {
        let inside = carried::contents(world, item);
        inside.iter().any(|&i| is(world, i, need))
    }
}

fn is(world: &World, item: Entity, need: &Need) -> bool {
    let defs = world.resource::<Defs>();
    let Some(def) = world
        .get::<Item>(item)
        .and_then(|i| defs.item(i.item_type_id))
    else {
        return false;
    };
    let is_a = |kind| def.medicine.as_ref().is_some_and(|m| m.kind == kind);
    let has = |does: &dyn Fn(&ReagentDef) -> bool| {
        let mix = medicine::contents(world, item).unwrap_or_default();
        defs.reagents
            .iter()
            .any(|r| mix.get(r.reagent) > 0 && does(r))
    };
    match *need {
        Need::Use(Remedy::Stabilise) => is_dose(world, item) && has(&|r| r.stabilise),
        Need::Use(Remedy::Heal(kind)) => is_dose(world, item) && has(&|r| super::heals(r, kind)),
        Need::Use(Remedy::StopBleeding) => {
            def.wound_care.as_ref().is_some_and(|w| w.stops_bleeding)
        }
        Need::Use(Remedy::Dress(kind)) => {
            let care = def.wound_care.as_ref();
            care.is_some_and(|w| w.heal.iter().any(|&(k, _)| k == kind))
        }
        Need::Use(Remedy::Feed) => def.food.is_some(),
        Need::Use(_) => false,
        Need::Dose(organ) => is_a(MedicineKind::Syringe) && has(&|r| super::mends(r, organ)),
        Need::Syringe => {
            let empty = medicine::contents(world, item).is_some_and(|m| m.is_empty());
            is_a(MedicineKind::Syringe) && empty
        }
        Need::Bottle(organ) => is_a(MedicineKind::Bottle) && has(&|r| super::mends(r, organ)),
        Need::Blood(kind) => {
            let suits = def
                .blood_bag
                .is_some_and(|b| b.blood_type.can_give_to(kind));
            let full = suits && iv::blood_left(world, item).is_some_and(|left| left > 0);
            let makes_blood = is_a(MedicineKind::Bottle) && has(&|r| r.blood > 0);
            (full || makes_blood) && !is_dripping(world, item)
        }
        Need::Organ(organ) => def.organ.is_some_and(|o| o.kind == organ.kind()),
        Need::Chosen(id) => world.get::<PersistId>(item) == Some(&PersistId(id)),
        Need::Tools(ref all) => all.iter().all(|&s| tool_for(world, item, s).is_some()),
    }
}

/// Whether `item` is taken just as it is, and used up.
fn is_dose(world: &World, item: Entity) -> bool {
    let def = medicine::medicine_def(world, item);
    def.is_some_and(|m| matches!(m.kind, MedicineKind::Pill | MedicineKind::Medipen))
}

/// Whether someone is hooked up to the bag or bottle `item`.
fn is_dripping(world: &World, item: Entity) -> bool {
    let id = world.get::<PersistId>(item).map(|p| p.0);
    read::with::<IvLine>(world).any(|(_, line)| Some(line.bag) == id)
}

/// The best tool for `step` among what `kit` holds.
pub(super) fn tool_for(world: &World, kit: Entity, step: SurgeryStep) -> Option<Entity> {
    let def = &world.resource::<Defs>().surgery;
    let chance = |&item: &Entity| {
        let tool = def.tool(world.get::<Item>(item)?.item_type_id)?;
        tool.steps.contains(&step).then_some(tool.chance)
    };
    let inside = carried::contents(world, kit).iter().copied();
    inside
        .filter(|i| chance(i).is_some())
        .max_by_key(|i| chance(i))
}
