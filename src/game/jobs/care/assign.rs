//! Who looks after whom, worked out as often as other supplies are looked
//! for. Care comes before every other job, and takes people off theirs.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::super::board::{nearest_stack, SUPPLY_LOOK_TICKS};
use super::super::{abort, hurt_by_air, JobAssignment, JobKind, JobStage, Load};
use super::{fits, wants, Remedy};
use crate::game::ai::Engaged;
use crate::game::allegiance::allegiance_of;
use crate::game::defs::Defs;
use crate::game::engine::PossessedActor;
use crate::game::equipment::carried;
use crate::game::equipment::rules::pickup_room;
use crate::game::grid::Grids;
use crate::game::medical::treatment::is_treated;
use crate::game::medical::{is_downed, is_lying, lying_on, Body, Treating};
use crate::game::pathfinding::{find_nearest_across, MAX_SEARCH_NODES};
use crate::game::pawn_orders::{beside, can_stand, steps_to, GraceWait, OrderQueue};
use crate::game::persist_index::by_id;
use crate::game::read;
use crate::game::schedule::TickCount;
use crate::game::skills::{may_take, work_level, Work};
use crate::game::workplace::level_of;
use crate::game::world::{Item, PersistId, Piloting, Position, TileKind, WorkingOn};

/// Dressings brought at once: a bad wound takes more than one,
/// and it is seldom the only one.
const DRESSINGS: u16 = 3;

/// See to every hurt one of the player's `people`, the urgent first;
/// whoever gets something to do is taken off `free`.
pub(in crate::game::jobs) fn assign(
    world: &mut World,
    grids: &Grids,
    people: &[Entity],
    free: &mut Vec<Entity>,
) {
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    if !tick.is_multiple_of(SUPPLY_LOOK_TICKS) {
        return;
    }
    let ours: Vec<Entity> = people
        .iter()
        .copied()
        .filter(|&who| allegiance_of(world, who).is_player())
        .collect();
    let mut patients: Vec<(Entity, Vec<Remedy>)> = ours
        .iter()
        .map(|&who| (who, wants(world, who)))
        .filter(|(_, wants)| !wants.is_empty())
        .collect();
    patients.sort_by_key(|(_, wants)| !is_urgent(wants));
    for (patient, wants) in patients {
        let given = if is_lying(world, patient) {
            see_to(world, grids, &ours, patient, &wants)
        } else {
            get_help(world, grids, &ours, patient, &wants)
        };
        if let Some((who, job)) = given {
            free.retain(|&f| f != who);
            give(world, who, job);
        }
    }
}

fn is_urgent(wants: &[Remedy]) -> bool {
    wants.iter().any(|w| w.is_urgent())
}

/// `who` leaves what they do and takes `job`.
fn give(world: &mut World, who: Entity, job: JobKind) {
    abort(world, who);
    world.entity_mut(who).remove::<WorkingOn>();
    let mut assignment = JobAssignment::new(job);
    if let JobKind::Treat { load, .. } = job {
        if carried::find_by_id(world, who, load.item).is_some() {
            assignment.stage = JobStage::Deliver;
        }
    }
    world.entity_mut(who).insert(assignment);
}

/// What is done for `patient`, who lies there, and by whom.
fn see_to(
    world: &World,
    grids: &Grids,
    ours: &[Entity],
    patient: Entity,
    wants: &[Remedy],
) -> Option<(Entity, JobKind)> {
    let id = world.get::<PersistId>(patient)?.0;
    let cared_for = |job: &JobKind| {
        matches!(*job, JobKind::Treat { patient, .. } | JobKind::CarryToBed { patient, .. }
            if patient == id)
    };
    if jobs(world, ours).any(|j| cared_for(&j)) {
        return None;
    }
    let urgent = is_urgent(wants);
    let who = carer(world, grids, ours, patient, urgent)?;
    let bed = || {
        let bed = bed_to_carry_to(world, grids, ours, patient)?;
        Some((who, JobKind::CarryToBed { patient: id, bed }))
    };
    // What can't wait is done on the spot, the rest in a bed.
    let first = |urgent: bool| {
        let of = wants.iter().filter(|w| w.is_urgent() == urgent);
        of.copied()
            .find_map(|w| Some((who, treat(world, grids, who, id, w)?)))
    };
    first(true).or_else(bed).or_else(|| first(false))
}

/// What `patient`, still on their feet, does about it: lie down to be
/// looked after, or with nobody to do so see to it themselves. Nothing when
/// there is nothing to treat them with.
fn get_help(
    world: &World,
    grids: &Grids,
    ours: &[Entity],
    patient: Entity,
    wants: &[Remedy],
) -> Option<(Entity, JobKind)> {
    let busy = is_caring(world, patient) || is_treated(world, patient);
    if busy || !can_be_sent(world, patient) {
        return None;
    }
    let job = world.get::<JobAssignment>(patient).map(|a| a.job);
    if matches!(job, Some(JobKind::LieDown { .. })) {
        return None; // on their way to one
    }
    let here = *world.get::<Position>(patient)?;
    let id = world.get::<PersistId>(patient)?.0;
    if hurt_by_air(world, grids, patient, here) {
        return None;
    }
    let myself = wants
        .iter()
        .find_map(|&w| treat(world, grids, patient, id, w))?;
    let others = ours.iter().any(|&o| can_care(world, grids, o, patient));
    if !others {
        return Some((patient, myself));
    }
    let bed = free_bed(world, grids, ours, here, |_| true).unwrap_or(here);
    Some((patient, JobKind::LieDown { bed }))
}

/// Whether lying in bed is of any use to `patient`: someone else could treat
/// them, and there is something to do it with.
pub(super) fn is_worth_waiting(world: &World, grids: &Grids, patient: Entity) -> bool {
    let Some(&here) = world.get::<Position>(patient) else {
        return false;
    };
    let mut others: Vec<Entity> = read::with::<crate::game::test_room::Crew>(world)
        .map(|(e, _)| e.id())
        .collect();
    others.retain(|&o| can_care(world, grids, o, patient));
    if others.is_empty() {
        return false;
    }
    let defs = world.resource::<Defs>();
    let there_is = |w: &Remedy| {
        let brought = others.iter().any(|&o| carries(world, o, *w).is_some());
        brought || nearest_stack(world, grids, |k| fits(defs, *w, k), here).is_some()
    };
    let wants = wants(world, patient);
    let being_treated = world.get::<PersistId>(patient).is_some_and(|id| {
        jobs(world, &others).any(|j| matches!(j, JobKind::Treat { patient, .. } if patient == id.0))
    });
    being_treated || wants.iter().any(|w| *w != Remedy::Feed && there_is(w))
}

/// `who` brings what `remedy` calls for to the patient `id`; `None` when
/// there is none they can get.
fn treat(world: &World, grids: &Grids, who: Entity, id: u64, remedy: Remedy) -> Option<JobKind> {
    let here = *world.get::<Position>(who)?;
    let job = |source, item| {
        let count = match remedy {
            Remedy::Dress(_) | Remedy::StopBleeding => DRESSINGS,
            _ => 1,
        };
        JobKind::Treat {
            patient: id,
            load: Load {
                source,
                item,
                count,
            },
        }
    };
    if let Some(item) = carries(world, who, remedy) {
        return Some(job(here, item));
    }
    let defs = world.resource::<Defs>();
    let (source, item) = nearest_stack(world, grids, |k| fits(defs, remedy, k), here)?;
    let room = pickup_room(world, who, by_id(world, item)?) > 0;
    let safe = !super::super::in_hazard(world, grids, who, here, source);
    (room && safe).then(|| job(source, item))
}

/// Something `who` carries that does for `remedy`.
fn carries(world: &World, who: Entity, remedy: Remedy) -> Option<u64> {
    let defs = world.resource::<Defs>();
    let all = carried::carried(world, who).into_iter();
    let mut good = all.filter(|c| {
        let kind = world.get::<Item>(c.item).map(|i| i.item_type_id);
        kind.is_some_and(|k| fits(defs, remedy, k))
    });
    good.find_map(|c| world.get::<PersistId>(c.item).map(|id| id.0))
}

/// The jobs `people` have.
fn jobs<'a>(world: &'a World, people: &'a [Entity]) -> impl Iterator<Item = JobKind> + 'a {
    let all = people.iter().filter_map(|&w| world.get::<JobAssignment>(w));
    all.map(|a| a.job)
}

/// Whether `who` does what the crew decide among themselves: up, not
/// possessed, under orders, at a helm or in a fight.
fn can_be_sent(world: &World, who: Entity) -> bool {
    let possessed = world.get_resource::<PossessedActor>().and_then(|p| p.0);
    let person = world.entity(who);
    possessed != Some(who)
        && !person.contains::<OrderQueue>()
        && !person.contains::<GraceWait>()
        && !person.contains::<Engaged>()
        && !person.contains::<Piloting>()
        && person
            .get::<Body>()
            .is_some_and(|b| !b.dead && !is_downed(world, who))
}

/// Whether `who` looks after someone now.
fn is_caring(world: &World, who: Entity) -> bool {
    let job = world.get::<JobAssignment>(who).map(|a| a.job);
    world.get::<Treating>(who).is_some()
        || matches!(
            job,
            Some(JobKind::Treat { .. } | JobKind::CarryToBed { .. })
        )
}

/// Whether `who` could look after `patient`, once done with anyone else.
fn can_care(world: &World, grids: &Grids, who: Entity, patient: Entity) -> bool {
    let Some(&at) = world.get::<Position>(patient) else {
        return false;
    };
    who != patient
        && can_be_sent(world, who)
        && !is_lying(world, who)
        && allegiance_of(world, who).is_player()
        && may_take(world, who, Work::Treat)
        && !hurt_by_air(world, grids, who, at)
}

/// Who looks after `patient`: whoever knows most about medicine. If that
/// one has another patient an `urgent` one gets the next best; others wait.
fn carer(
    world: &World,
    grids: &Grids,
    ours: &[Entity],
    patient: Entity,
    urgent: bool,
) -> Option<Entity> {
    let mut able: Vec<Entity> = ours
        .iter()
        .copied()
        .filter(|&who| can_care(world, grids, who, patient))
        .collect();
    able.sort_by_key(|&who| std::cmp::Reverse(work_level(world, who, Work::Treat)));
    let to = *world.get::<Position>(patient)?;
    let defs = world.resource::<Defs>();
    let gets_there = |who: Entity| {
        let from = world.get::<Position>(who).copied();
        from.is_some_and(|from| steps_to(defs, grids, from, to).is_some())
    };
    for who in able {
        let busy = is_caring(world, who);
        if !busy && gets_there(who) {
            return Some(who);
        }
        if busy && !urgent {
            return None;
        }
    }
    None
}

/// Whether `at` is a bed of any kind.
fn is_bed(grids: &Grids, at: Position) -> Option<TileKind> {
    let kind = level_of(grids, at)?.tile_map.tile(at.x, at.y)?;
    let beds = [TileKind::MedicalBed, TileKind::Sleeper, TileKind::Bunk];
    beds.contains(&kind).then_some(kind)
}

/// Whether nobody lies in the bed at `at`, or is on the way to.
fn is_free(world: &World, ours: &[Entity], at: Position) -> bool {
    let meant = |job: JobKind| matches!(job, JobKind::LieDown { bed } | JobKind::CarryToBed { bed, .. } if bed == at);
    lying_on(world, at).is_none() && !jobs(world, ours).any(meant)
}

/// The nearest free medical bed to `from` that `will_do`, else the nearest
/// bunk.
fn free_bed(
    world: &World,
    grids: &Grids,
    ours: &[Entity],
    from: Position,
    will_do: impl Fn(Position) -> bool,
) -> Option<Position> {
    let defs = world.resource::<Defs>();
    [TileKind::MedicalBed, TileKind::Bunk]
        .into_iter()
        .find_map(|kind| {
            let goal =
                |at| is_bed(grids, at) == Some(kind) && is_free(world, ours, at) && will_do(at);
            let way = find_nearest_across(grids, defs, from, MAX_SEARCH_NODES, goal)?;
            Some(way.last().copied().unwrap_or(from))
        })
}

/// The bed a collapsed `patient` is dragged to: on their level, for a hold
/// breaks on stairs, and with a way off it on two sides, for the one who
/// pulls goes over it. `None` for those in one, or who can get up.
fn bed_to_carry_to(
    world: &World,
    grids: &Grids,
    ours: &[Entity],
    patient: Entity,
) -> Option<Position> {
    let here = *world.get::<Position>(patient)?;
    if !is_downed(world, patient) || is_bed(grids, here).is_some() {
        return None;
    }
    let defs = world.resource::<Defs>();
    let will_do = |at: Position| {
        let sides = beside(at).filter(|&(side, _)| can_stand(defs, grids, side));
        (at.grid, at.z) == (here.grid, here.z) && sides.count() >= 2
    };
    free_bed(world, grids, ours, here, will_do)
}
