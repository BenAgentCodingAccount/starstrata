//! The dispatcher: at the start of `crew_plan_system`, blueprints that have
//! all they need become sites, then each open job on the board goes to the
//! free crew member closest to where it starts (by steps; of equals the
//! most skilled at the work, then the lowest `PersistId`). Whoever is still free then gets tidying
//! ([`super::tidy`]), and then the sensor consoles nobody is at, for which
//! skill counts before distance. Off shift ([`crate::game::clock`]) they take
//! only what can't wait: fires, the hurt, a meal, arms.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::board::{offer_jobs, promote_ready, sensor_jobs};
use super::{job_cost, may_start, JobAssignment, JobKind};
use crate::game::clock::is_on_shift;
use crate::game::engine::PossessedActor;
use crate::game::equipment::Equipment;
use crate::game::fast_hash::FastSet;
use crate::game::grid::Grids;
use crate::game::medical::Treating;
use crate::game::pathfinding::walkable_from;
use crate::game::pawn_orders::{least_steps, path_ends, steps_to, GraceWait, OrderQueue};
use crate::game::spacewalk;
use crate::game::test_room::Crew;
use crate::game::world::{Piloting, Position, WorkingOn};
use crate::game::Defs;

/// Give jobs to the free among `people` (in `PersistId` order).
pub(crate) fn assign(world: &mut World, grids: &Grids, people: &[Entity]) {
    promote_ready(world, grids);
    leave_consoles(world, people);
    let mut free: Vec<Entity> = people
        .iter()
        .copied()
        .filter(|&who| is_free(world, who))
        .collect();
    super::firefight::assign(world, grids, people, &mut free);
    super::care::assign(world, grids, people, &mut free);
    super::meals::assign(world, grids, people, &mut free);
    super::arms::assign(world, grids, people, &mut free);
    super::arms::put_away(world, grids, &mut free);
    // The rest is work, for those on shift; the others only put away what
    // they still hold.
    let (on, mut off): (Vec<_>, Vec<_>) = free.into_iter().partition(|&w| is_on_shift(world, w));
    let mut free = on;
    if !off.is_empty() {
        super::carried::stow(world, grids, &mut off);
    }
    super::bodies::assign(world, grids, &mut free);
    super::outside::assign(world, grids, &mut free);
    // Materials in their hands go to what lacks them before anyone fetches
    // more.
    super::carried::supply(world, grids, &mut free);
    // The board's searches are for nothing with nobody to take a job.
    if free.is_empty() {
        return;
    }
    let mut known = Regions::default();
    let mut able = in_good_air(world, grids, &free);
    // Who takes a job changes nothing for the others, so they all start once
    // it is known who does what.
    let mut takers: Vec<(Entity, JobKind)> = Vec::new();
    if !able.is_empty() {
        offer_jobs(world, grids, |job| {
            if let Some(i) = best_for(world, grids, &able, &job, &mut known) {
                takers.push((able.remove(i), job));
            }
            !able.is_empty()
        });
    }
    for (who, job) in takers {
        take(world, &mut free, who, job);
    }
    let still_free = free.len();
    let piles = super::carried::stow(world, grids, &mut free);
    if free.len() < still_free {
        able.retain(|who| free.contains(who));
    }
    // Then tidying, for whoever is still free, and last of all a sensor
    // console to sit at.
    // Where each stack goes is a search: not for nothing, with nobody who
    // could carry one.
    if able
        .iter()
        .any(|&who| world.get::<Equipment>(who).is_some())
    {
        for job in super::tidy::tidy_jobs(world, grids, free.len(), piles) {
            if let Some(i) = best_for(world, grids, &able, &job, &mut known) {
                take(world, &mut free, able.remove(i), job);
            }
        }
    }
    if able.is_empty() {
        return;
    }
    for job in sensor_jobs(world, grids) {
        if let Some(i) = most_skilled_for(world, grids, &able, &job) {
            take(world, &mut free, able.remove(i), job);
        }
    }
}

/// Sitting at a console has no end, so those whose shift is over get up.
fn leave_consoles(world: &mut World, people: &[Entity]) {
    for &who in people {
        let job = world.get::<JobAssignment>(who).map(|a| a.job);
        if matches!(job, Some(JobKind::ManSensors { .. })) && !is_on_shift(world, who) {
            super::abort(world, who);
        }
    }
}

/// `who` takes `job`, and is free no more.
fn take(world: &mut World, free: &mut Vec<Entity>, who: Entity, job: JobKind) {
    free.retain(|&f| f != who);
    world.entity_mut(who).insert(JobAssignment::new(job));
}

/// Those of `free` the air they stand in does not hurt. Nobody else may take
/// any job ([`super::can_take_job`]), so they are left out once rather than
/// asked about for each.
fn in_good_air(world: &World, grids: &Grids, free: &[Entity]) -> Vec<Entity> {
    let hurt = |who: Entity| {
        let here = world.get::<Position>(who).copied();
        here.is_some_and(|here| super::hurt_by_air(world, grids, who, here))
    };
    free.iter().copied().filter(|&who| !hurt(who)).collect()
}

/// Of `free`, the most skilled at `job` who can take it, then the lowest
/// `PersistId`. Its index in `free`. For work that goes on for long, where
/// skill counts for more than the walk; and it finds the way for one person,
/// not for each of them as [`best_for`] must.
fn most_skilled_for(world: &World, grids: &Grids, free: &[Entity], job: &JobKind) -> Option<usize> {
    let work = super::job_work(world, job);
    let level = |who| work.map_or(0, |w| crate::game::skills::work_level(world, who, w));
    let mut order: Vec<usize> = (0..free.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(level(free[i])));
    let able = |&i: &usize| job_cost(world, grids, free[i], job).is_some();
    order.into_iter().find(able)
}

/// Where crew can walk to from places somebody found no way from: worked out
/// once for all the jobs handed out in a tick, in which no tile changes.
#[derive(Default)]
pub(super) struct Regions {
    places: Vec<FastSet<Position>>,
    /// Whose places were looked at, those with too many to keep too.
    from: FastSet<Position>,
}

impl Regions {
    /// Whether someone at `here` surely has no way to any of `ends`.
    fn cut_off(&self, here: Position, ends: &[Position]) -> bool {
        let shut = |places: &FastSet<Position>| !ends.iter().any(|end| places.contains(end));
        let mut around = self.places.iter().filter(|places| places.contains(&here));
        around.any(shut)
    }

    /// Work out where one can walk to from `here`, unless it was.
    fn look(&mut self, grids: &Grids, defs: &Defs, here: Position) {
        if self.from.insert(here) {
            self.places.extend(walkable_from(grids, defs, here));
        }
    }
}

/// Of `free`, the one to take `job`: the closest by steps, then the most
/// skilled at its work ([`super::job_work`]), then the lowest `PersistId`
/// (`free` is in that order). Its index in `free`.
///
/// They are looked at from the nearest in a straight line outwards, up to
/// the first who can't be closer than the best so far, so most need no
/// search for a path. Once someone has no way there, where they can walk is
/// `known`, and nobody in there needs a search for what is not.
pub(super) fn best_for(
    world: &World,
    grids: &Grids,
    free: &[Entity],
    job: &JobKind,
    known: &mut Regions,
) -> Option<usize> {
    let defs = world.resource::<Defs>();
    let work = super::job_work(world, job);
    let least = |(i, &who): (usize, &Entity)| {
        let here = *world.get::<Position>(who)?;
        Some((least_steps(defs, grids, here, job.start())?, i))
    };
    let mut nearest: Vec<(usize, usize)> = free.iter().enumerate().filter_map(least).collect();
    nearest.sort_unstable();
    let mut best: Option<(usize, std::cmp::Reverse<u8>, usize)> = None;
    let ends = path_ends(defs, grids, job.start());
    for (least, i) in nearest {
        if best.is_some_and(|(cost, ..)| least > cost) {
            break;
        }
        let Some(here) = may_start(world, grids, free[i], job) else {
            continue;
        };
        let out = spacewalk::is_suited(world, free[i]);
        let inside = !out && !spacewalk::is_outside(grids, here);
        if inside && known.cut_off(here, &ends) {
            continue;
        }
        let Some(cost) = steps_to(defs, grids, here, job.start(), out) else {
            if inside {
                known.look(grids, defs, here);
            }
            continue;
        };
        let skill = work.map_or(0, |w| crate::game::skills::work_level(world, free[i], w));
        let found = (cost, std::cmp::Reverse(skill), i);
        best = Some(best.map_or(found, |b| found.min(b)));
    }
    best.map(|(.., i)| i)
}

/// Whether `who` is crew free to take a job: up (nobody at rest, or on a
/// table or a drip, gets up for one), not possessed or broken down, with no
/// orders or wait after them, no job, and not busy at a site, a patient, a
/// helm or a fight.
pub(crate) fn is_free(world: &World, who: Entity) -> bool {
    let possessed = world.get_resource::<PossessedActor>().and_then(|p| p.0);
    let Some(person) = world.get_entity(who) else {
        return false;
    };
    person.contains::<Crew>()
        && possessed != Some(who)
        && !crate::game::medical::is_lying(world, who)
        && !crate::game::mood::breakdown::is_broken(world, who)
        && !person.contains::<OrderQueue>()
        && !person.contains::<GraceWait>()
        && !person.contains::<JobAssignment>()
        && !person.contains::<WorkingOn>()
        && !person.contains::<Treating>()
        && !person.contains::<crate::game::looting::Looting>()
        && !person.contains::<Piloting>()
        && !person.contains::<crate::game::ai::Engaged>()
}
