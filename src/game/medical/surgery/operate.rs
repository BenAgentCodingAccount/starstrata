//! Doing one surgery step: checks, the roll, and what the step does.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::{options, parts, steps, Operation, OperationKind, OrganDamage, SurgeryStep};
use crate::game::defs::Defs;
use crate::game::equipment::outside::in_reach;
use crate::game::equipment::Equipment;
use crate::game::grid::Grids;
use crate::game::medical::{is_lying, orders, Body, DamageKind, MedicalOrder, Organ};
use crate::game::mood::{self, Cause};
use crate::game::read;
use crate::game::rng::SimRng;
use crate::game::skills;
use crate::game::world::{Item, PersistId, Position};

/// Why a surgery step did nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurgeryRefusal {
    /// No such patient within reach.
    OutOfReach,
    /// The patient is not lying down.
    NotLying,
    /// The held item can't do that now.
    WrongTool,
}

/// What became of a step that was tried.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepOutcome {
    Done(SurgeryStep),
    Failed(SurgeryStep),
}

/// `who` does a step on `patient_id` (lying within reach) with the item
/// in their active hand: the first step of the operation `start`, or the
/// next step of the one under way (`None`).
pub fn operate(
    world: &mut World,
    grids: &Grids,
    who: Entity,
    patient_id: u64,
    start: Option<(OperationKind, Organ)>,
) -> Result<StepOutcome, SurgeryRefusal> {
    let held = world
        .get::<Equipment>(who)
        .and_then(|e| e.get(e.active.slot()));
    operate_with(world, grids, who, patient_id, start, held)
}

/// [`operate`] with the item `held`, wherever `who` carries it.
pub(crate) fn operate_with(
    world: &mut World,
    grids: &Grids,
    who: Entity,
    patient_id: u64,
    start: Option<(OperationKind, Organ)>,
    held: Option<Entity>,
) -> Result<StepOutcome, SurgeryRefusal> {
    let patient = read::with::<Body>(world)
        .find(|(e, _)| e.get::<PersistId>().is_some_and(|p| p.0 == patient_id))
        .map(|(e, _)| e.id())
        .ok_or(SurgeryRefusal::OutOfReach)?;
    let at = *world
        .get::<Position>(patient)
        .ok_or(SurgeryRefusal::OutOfReach)?;
    if !in_reach(world, who, &at) {
        return Err(SurgeryRefusal::OutOfReach);
    }
    if !is_lying(world, patient) {
        return Err(SurgeryRefusal::NotLying);
    }
    let body = world
        .get::<Body>(patient)
        .ok_or(SurgeryRefusal::OutOfReach)?;
    let open = super::open_on(world, patient);
    let defs = world.resource::<Defs>();
    let held_item = held.and_then(|e| world.get::<Item>(e));
    let option = options(defs, held_item, body, open)
        .into_iter()
        .find(|o| o.start == start)
        .ok_or(SurgeryRefusal::WrongTool)?;
    let op = match start {
        Some((kind, organ)) => Operation {
            kind,
            organ,
            done: 0,
        },
        None => open.ok_or(SurgeryRefusal::WrongTool)?,
    };
    // Scaled by the surgeon's Medicine, never past certain.
    let skill = skills::rate(world, who, skills::Work::Surgery);
    let chance =
        (chance(world, grids, held_item.map(|i| i.item_type_id), at) * skill / 100).min(100);
    let roll = world.resource_mut::<SimRng>().range(1, 100);
    let organ = world
        .resource::<Defs>()
        .medical
        .organ(op.organ)
        .name
        .clone();
    let well = roll <= chance;
    let taught = match well {
        true => skills::Amount::Done,
        false => skills::Amount::Tick,
    };
    skills::practise(world, who, skills::Work::Surgery, taught);
    crate::game::activity::other::operated(world, who, patient, (option.step, &organ), well);
    if !well {
        fail(world, patient, op.organ);
        if start.is_some() {
            world.entity_mut(patient).insert(op);
        }
        return Ok(StepOutcome::Failed(option.step));
    }
    finish_step(world, who, patient, held, op, option.step);
    Ok(StepOutcome::Done(option.step))
}

/// The chance of a step, in percent: the surface's times the tool's (an
/// organ being put in is handled as a sure tool).
fn chance(world: &World, grids: &Grids, tool: Option<u16>, at: Position) -> u32 {
    let def = &world.resource::<Defs>().surgery;
    let surface = grids
        .get(at.grid)
        .and_then(|g| g.level(at.z))
        .and_then(|l| l.tile_map.tile(at.x, at.y));
    let tool = tool.and_then(|t| def.tool(t)).map_or(100, |t| t.chance);
    def.surface_chance(surface) * tool / 100
}

/// A failed step hurts the organ's part.
fn fail(world: &mut World, patient: Entity, organ: Organ) {
    let def = world.resource::<Defs>();
    let medical = def.medical.clone();
    let brute = def.surgery.fail_brute;
    let part = medical.organ(organ).part;
    if let Some(mut body) = world.get_mut::<Body>(patient) {
        body.hurt(&medical, DamageKind::Brute, Some(part), brute);
        body.check_death(&medical);
    }
}

/// A step went well: do it, and move the operation on (or end it).
fn finish_step(
    world: &mut World,
    who: Entity,
    patient: Entity,
    held: Option<Entity>,
    mut op: Operation,
    step: SurgeryStep,
) {
    match step {
        SurgeryStep::Mend => {
            let def = world.resource::<Defs>().medical.clone();
            if let Some(mut body) = world.get_mut::<Body>(patient) {
                body.mend(&def, op.organ);
            }
        }
        SurgeryStep::Extract => {
            extract(world, patient, op.kind, op.organ);
            if op.kind == OperationKind::Remove {
                orders::done(world, patient, |o| o == MedicalOrder::Extract(op.organ));
            }
        }
        SurgeryStep::Implant => {
            if let Some(organ_item) = held {
                implant(world, who, patient, op.organ, organ_item);
                let put_in =
                    |o| matches!(o, MedicalOrder::Install { organ, .. } if organ == op.organ);
                orders::done(world, patient, put_in);
            }
        }
        _ => {}
    }
    let all = steps(&world.resource::<Defs>().surgery, op.kind, op.organ);
    let last = all.len() - 1;
    let closing = step == SurgeryStep::Cauterize;
    if closing || usize::from(op.done) >= last {
        world.entity_mut(patient).remove::<Operation>();
        return;
    }
    op.done += 1;
    world.entity_mut(patient).insert(op);
}

/// Take `organ` out of `patient`: it lies beside them as an item keeping
/// its damage, and the body is without it. A hand that goes lets go.
fn extract(world: &mut World, patient: Entity, op_kind: OperationKind, organ: Organ) {
    let medical = world.resource::<Defs>().medical.clone();
    let Some(at) = world.get::<Position>(patient).copied() else {
        return;
    };
    let Some(mut body) = world.get_mut::<Body>(patient) else {
        return;
    };
    let Some((part, damage)) = body.take_out(&medical, organ) else {
        return;
    };
    body.check_death(&medical);
    parts::lay_out(world, at, organ, part, damage);
    if part.grown && op_kind == OperationKind::Remove {
        // Taken from someone to be used: nobody likes that.
        mood::everyone_remembers(world, Cause::Harvested, None);
    }
    super::super::sever::let_go(world, patient);
}

/// Put the held organ item into `patient`, where it was missing.
fn implant(world: &mut World, who: Entity, patient: Entity, organ: Organ, item: Entity) {
    let damage = world.get::<OrganDamage>(item).map_or(0, |d| d.0);
    let part = world.get::<Item>(item);
    let Some((_, part)) = part.and_then(|i| parts::part_of(world, i)) else {
        return;
    };
    if crate::game::equipment::stock::use_one(world, who, item).is_err() {
        return;
    }
    let medical = world.resource::<Defs>().medical.clone();
    if let Some(mut body) = world.get_mut::<Body>(patient) {
        body.install(&medical, organ, part, damage);
    }
}
