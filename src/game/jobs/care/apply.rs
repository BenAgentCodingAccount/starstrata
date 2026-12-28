//! Using what one has on a patient beside them.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::supplies::{carries, part_for, tool_for, Need};
use super::Remedy;
use crate::game::defs::Defs;
use crate::game::grid::Grids;
use crate::game::medical::surgery::{open_on, operate_with, steps};
use crate::game::medical::{iv, medicine, treatment, Body, BodyPart, DamageKind, Organ};
use crate::game::medical::{IvLine, SurgeryStep};
use crate::game::world::{PersistId, Position};

/// What came of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Used {
    /// Done, or under way.
    Yes,
    /// A step of an operation has begun: [`operate_step`] when its time is up.
    Step,
    /// It can't be done.
    No,
}

fn id_of(world: &World, e: Entity) -> u64 {
    world.get::<PersistId>(e).map_or(0, |p| p.0)
}

/// `who` gives `patient`, beside them or themself, `remedy` with what they
/// have on them.
pub(super) fn apply(
    world: &mut World,
    grids: &Grids,
    who: Entity,
    patient: Entity,
    remedy: Remedy,
) -> Used {
    let worked = match remedy {
        Remedy::Operate(..) | Remedy::Ordered(..) => {
            let ticks = world.resource::<Defs>().surgery.step_ticks;
            let begun = treatment::hold_still(world, who, patient, ticks);
            return if begun { Used::Step } else { Used::No };
        }
        Remedy::Transfuse => transfuse(world, grids, who, patient),
        Remedy::HealOrgan(organ) => inject(world, who, patient, organ),
        _ => {
            let item = carries(world, who, &Need::Use(remedy));
            item.is_some_and(|i| treat(world, who, patient, i, worst_part(world, patient, remedy)))
        }
    };
    if worked {
        Used::Yes
    } else {
        Used::No
    }
}

fn treat(world: &mut World, who: Entity, patient: Entity, item: Entity, part: BodyPart) -> bool {
    let to = (patient != who).then(|| id_of(world, patient));
    treatment::start(world, who, id_of(world, item), part, to).is_ok()
}

/// The part of `patient` an item for `remedy` goes on: the worst.
fn worst_part(world: &World, patient: Entity, remedy: Remedy) -> BodyPart {
    let Some(body) = world.get::<Body>(patient) else {
        return BodyPart::Chest;
    };
    let need = |&p: &BodyPart| match remedy {
        Remedy::StopBleeding => body.bleeding[p.index()],
        Remedy::Dress(DamageKind::Brute) => body.part(p).brute,
        Remedy::Dress(_) => body.part(p).burn,
        _ => 0,
    };
    let worst = BodyPart::ALL.into_iter().max_by_key(need);
    worst.unwrap_or(BodyPart::Chest)
}

/// Inject what mends `organ`, drawn from its bottle first: never so much
/// that it harms.
fn inject(world: &mut World, who: Entity, patient: Entity, organ: Organ) -> bool {
    let filled = carries(world, who, &Need::Dose(organ));
    let syringe = filled.or_else(|| {
        let syringe = carries(world, who, &Need::Syringe)?;
        let bottle = carries(world, who, &Need::Bottle(organ))?;
        let defs = world.resource::<Defs>();
        let drug = defs.reagents.iter().find(|r| super::mends(r, organ))?;
        let most = match drug.overdose {
            0 => u32::MAX,
            most => most,
        };
        medicine::draw(world, bottle, syringe, most).ok()?;
        Some(syringe)
    });
    syringe.is_some_and(|s| treat(world, who, patient, s, BodyPart::Chest))
}

/// Hang blood on the stand beside `patient` and hook them up to it.
fn transfuse(world: &mut World, grids: &Grids, who: Entity, patient: Entity) -> bool {
    let at = world.get::<Position>(patient).copied();
    let kind = world.get::<Body>(patient).map(|b| b.blood_type);
    let bag = kind.and_then(|k| carries(world, who, &Need::Blood(k)));
    let stand = at.and_then(|at| super::places::stand_by(grids, at));
    let (Some(stand), Some(bag)) = (stand, bag) else {
        return false;
    };
    let bag = id_of(world, bag);
    if iv::hang(world, grids, who, bag, stand).is_err() {
        return false;
    }
    iv::connect(world, who, patient, IvLine { stand, bag });
    true
}

/// The next step of the operation `patient` needs, with the tool for it.
pub(super) fn operate_step(
    world: &mut World,
    grids: &Grids,
    who: Entity,
    patient: Entity,
    remedy: Remedy,
) -> bool {
    let Some((kind, organ)) = remedy.operation() else {
        return false;
    };
    let open = open_on(world, patient);
    let all = steps(&world.resource::<Defs>().surgery, kind, organ);
    let next = all.get(open.map_or(0, |o| usize::from(o.done))).copied();
    let tool = next.and_then(|step| match step {
        SurgeryStep::Implant => carries(world, who, &part_for(world, patient, organ)),
        _ => {
            let kit = carries(world, who, &Need::Tools(vec![step]))?;
            tool_for(world, kit, step)
        }
    });
    let start = open.is_none().then_some((kind, organ));
    let id = id_of(world, patient);
    tool.is_some() && operate_with(world, grids, who, id, start, tool).is_ok()
}
