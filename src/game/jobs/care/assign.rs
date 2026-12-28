//! Who looks after whom, worked out as often as other supplies are looked
//! for. Care comes before every other job, and takes people off theirs.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::super::board::SUPPLY_LOOK_TICKS;
use super::super::{abort, hurt_by_air, JobAssignment, JobKind, JobStage, Load};
use super::ordered::is_tended;
use super::places::{better, will_do_here};
use super::supplies::{off_the_dead, supply, Supply};
use super::{our_crew, wants, Remedy};
use crate::game::ai::Engaged;
use crate::game::allegiance::allegiance_of;
use crate::game::defs::Defs;
use crate::game::engine::PossessedActor;
use crate::game::grid::Grids;
use crate::game::medical::orders;
use crate::game::medical::treatment::is_treated;
use crate::game::medical::{is_downed, is_lying, Body, DamageKind, IvLine, Treating};
use crate::game::medical::{MedicalOrder, MedicalOrders};
use crate::game::pawn_orders::{steps_to, GraceWait, OrderQueue};
use crate::game::read;
use crate::game::schedule::TickCount;
use crate::game::skills::{has_hands, may_take, work_level, Work};
use crate::game::world::{PersistId, Piloting, Position, WorkingOn};

/// Someone, and the job they get.
type Given = (Entity, JobKind);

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
    let ours = people.iter().copied();
    let ours: Vec<Entity> = ours
        .filter(|&who| allegiance_of(world, who).is_player())
        .collect();
    let tended: Vec<Entity> = ours
        .iter()
        .copied()
        .filter(|&w| is_tended(world, w))
        .collect();
    for who in tended {
        orders::tended(world, who);
    }
    // The dead, and enemies who are down, only as ordered.
    let mut others: Vec<(u64, Entity)> = read::with::<MedicalOrders>(world)
        .filter(|(e, _)| !ours.contains(&e.id()) && is_lying(world, e.id()))
        .filter_map(|(e, _)| Some((e.get::<PersistId>()?.0, e.id())))
        .collect();
    others.sort_unstable();
    let everyone = ours.into_iter().chain(others.into_iter().map(|(_, e)| e));
    let mut patients: Vec<(Entity, Vec<Remedy>)> = everyone
        .map(|who| (who, wants(world, who)))
        .filter(|(_, wants)| !wants.is_empty())
        .collect();
    let ordered = |who| orders::orders_of(world, who).contains(&MedicalOrder::Tend);
    patients.sort_by_key(|(who, wants)| (!is_urgent(wants), !ordered(*who), health(world, *who)));
    for (patient, wants) in patients {
        let given = if is_lying(world, patient) {
            see_to(world, grids, patient, &wants)
        } else {
            get_help(world, grids, patient, &wants)
        };
        if let Some((who, job)) = given {
            free.retain(|&f| f != who);
            give(world, who, job);
        }
    }
}

/// The worse off, the less.
fn health(world: &World, who: Entity) -> i32 {
    let def = &world.resource::<Defs>().medical;
    world
        .get::<Body>(who)
        .filter(|b| !b.dead)
        .map_or(i32::MAX, |b| b.health(def))
}

fn is_urgent(wants: &[Remedy]) -> bool {
    wants.iter().any(|w| w.is_urgent())
}

/// `who` leaves what they do and takes `job`.
pub(in crate::game::jobs) fn give(world: &mut World, who: Entity, job: JobKind) {
    abort(world, who);
    world.entity_mut(who).remove::<WorkingOn>();
    let mut assignment = JobAssignment::new(job);
    if let JobKind::Treat { load, .. } = job {
        if load.count == 0 {
            assignment.stage = JobStage::Deliver;
        }
    }
    world.entity_mut(who).insert(assignment);
}

/// What is done for `patient`, who lies there, and by whom.
fn see_to(world: &World, grids: &Grids, patient: Entity, wants: &[Remedy]) -> Option<Given> {
    let id = world.get::<PersistId>(patient)?.0;
    if is_seen_to(world, id) {
        return None;
    }
    let (who, is_best) = carer(world, grids, patient)?;
    let suits = |w: &&Remedy| supply(world, grids, who, patient, **w).is_some();
    // What can't wait is done on the spot, the rest where it is best done.
    let mut all = wants
        .iter()
        .filter(|w| will_do_somewhere(world, grids, patient, **w));
    let Some(&first) = all.find(suits) else {
        let off_the_dead = |&w: &Remedy| off_the_dead(world, grids, who, patient, w);
        if let Some(job) = wants.iter().find_map(off_the_dead) {
            return Some((who, job));
        }
        if wants.iter().all(|w| matches!(w, Remedy::Ordered(..))) {
            return None;
        }
        // Nothing to give them: a bed helps the collapsed all the same.
        let bed = better(world, grids, patient, Remedy::Dress(DamageKind::Brute));
        let bed = bed.filter(|_| is_downed(world, patient))?;
        return Some((who, JobKind::CarryToBed { patient: id, bed }));
    };
    if matches!(first, Remedy::Operate(..)) && !is_best {
        return None; // worth waiting for the best
    }
    if !first.is_urgent() {
        if let Some(bed) = better(world, grids, patient, first) {
            let carried = is_downed(world, patient);
            // Whoever can walks there themself ([`super::lie`]).
            return carried.then_some((who, JobKind::CarryToBed { patient: id, bed }));
        }
    }
    Some((who, treat(world, grids, who, patient, first)?))
}

/// The job for `who` of giving `patient` `remedy`; `None` when they can't.
pub(super) fn treat(
    world: &World,
    grids: &Grids,
    who: Entity,
    patient: Entity,
    remedy: Remedy,
) -> Option<JobKind> {
    let load = match supply(world, grids, who, patient, remedy)? {
        Supply::Fetch(load) => load,
        // On them already: nothing is fetched.
        Supply::Ready => Load {
            source: *world.get::<Position>(who)?,
            item: 0,
            count: 0,
        },
    };
    let patient = world.get::<PersistId>(patient)?.0;
    Some(JobKind::Treat { patient, load })
}

/// Whether `patient` lies where `remedy` can be given, or there is such a
/// place for them.
fn will_do_somewhere(world: &World, grids: &Grids, patient: Entity, remedy: Remedy) -> bool {
    will_do_here(world, grids, patient, remedy) || better(world, grids, patient, remedy).is_some()
}

/// Whether someone treats the patient `id`, or takes them to a bed.
fn is_seen_to(world: &World, id: u64) -> bool {
    jobs(world, &our_crew(world)).any(|job| {
        matches!(job, JobKind::Treat { patient, .. } | JobKind::CarryToBed { patient, .. }
            if patient == id)
    })
}

/// What `patient`, still on their feet, does about it: lie down to be
/// looked after, or with nobody to do so see to it themselves. Nothing when
/// there is nothing to treat them with.
fn get_help(world: &World, grids: &Grids, patient: Entity, wants: &[Remedy]) -> Option<Given> {
    let busy = is_caring(world, patient) || is_treated(world, patient);
    if busy || !can_be_sent(world, patient) {
        return None;
    }
    let job = world.get::<JobAssignment>(patient).map(|a| a.job);
    if matches!(job, Some(JobKind::LieDown { .. })) {
        return None; // on their way to one
    }
    let here = *world.get::<Position>(patient)?;
    if hurt_by_air(world, grids, patient, here) {
        return None;
    }
    if let Some(first) = help_to_come(world, grids, patient, wants) {
        let bed = better(world, grids, patient, first).unwrap_or(here);
        return Some((patient, JobKind::LieDown { bed }));
    }
    let myself = |&w: &Remedy| treat(world, grids, patient, patient, w);
    let off_the_dead = |&w: &Remedy| off_the_dead(world, grids, patient, patient, w);
    let job = wants.iter().find_map(myself);
    Some((
        patient,
        job.or_else(|| wants.iter().find_map(off_the_dead))?,
    ))
}

/// The first of `wants` that whoever would look after `patient` can do
/// something about.
fn help_to_come(world: &World, grids: &Grids, patient: Entity, wants: &[Remedy]) -> Option<Remedy> {
    let who = *carers(world, grids, patient).first()?;
    wants.iter().copied().find(|&w| {
        w != Remedy::Feed
            && will_do_somewhere(world, grids, patient, w)
            && supply(world, grids, who, patient, w).is_some()
    })
}

/// Whether it is of use to `patient` to stay lying where they are: a drip
/// runs, they are being seen to, or will be, and there is no better place.
pub(super) fn is_worth_waiting(world: &World, grids: &Grids, patient: Entity) -> bool {
    let id = world.get::<PersistId>(patient).map_or(0, |p| p.0);
    let short_of_blood = world.get::<Body>(patient).is_some_and(|b| b.blood_lost > 0);
    if (short_of_blood && world.get::<IvLine>(patient).is_some())
        || is_treated(world, patient)
        || is_seen_to(world, id)
    {
        return true;
    }
    let first = help_to_come(world, grids, patient, &wants(world, patient));
    first.is_some_and(|w| !is_lying(world, patient) || better(world, grids, patient, w).is_none())
}

/// The jobs `people` have.
fn jobs<'a>(world: &'a World, people: &'a [Entity]) -> impl Iterator<Item = JobKind> + 'a {
    let all = people.iter().filter_map(|&w| world.get::<JobAssignment>(w));
    all.map(|a| a.job)
}

/// Whether `who` does what the crew decide among themselves: up, not
/// possessed, under orders, at a helm or in a fight.
pub(in crate::game::jobs) fn can_be_sent(world: &World, who: Entity) -> bool {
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
pub(in crate::game::jobs) fn is_caring(world: &World, who: Entity) -> bool {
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
        && has_hands(world, who)
        && allegiance_of(world, who).is_player()
        && may_take(world, who, Work::Treat)
        && !hurt_by_air(world, grids, who, at)
}

/// Who could look after `patient`, whoever knows most about medicine first.
fn carers(world: &World, grids: &Grids, patient: Entity) -> Vec<Entity> {
    let mut able = our_crew(world);
    able.retain(|&who| can_care(world, grids, who, patient));
    able.sort_by_key(|&who| std::cmp::Reverse(work_level(world, who, Work::Treat)));
    able
}

/// Who looks after `patient`: the best of the [`carers`] who has no other
/// patient, and whether they are the best of all.
fn carer(world: &World, grids: &Grids, patient: Entity) -> Option<(Entity, bool)> {
    let to = *world.get::<Position>(patient)?;
    let defs = world.resource::<Defs>();
    let gets_there = |who: Entity| {
        let from = world.get::<Position>(who).copied();
        from.is_some_and(|from| steps_to(defs, grids, from, to, false).is_some())
    };
    let all = carers(world, grids, patient);
    let mut free = all.iter().copied().filter(|&who| !is_caring(world, who));
    let who = free.find(|&who| gets_there(who))?;
    Some((who, all.first() == Some(&who)))
}
