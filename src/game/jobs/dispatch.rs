//! The dispatcher: at the start of `crew_plan_system`, blueprints that have
//! all they need become sites, then each open job on the board goes to the
//! free crew member closest to where it starts (by steps; the lowest
//! `PersistId` of equals). Whoever is still free then gets tidying
//! ([`super::tidy`]).

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::board::{open_jobs, promote_ready};
use super::{job_cost, JobAssignment};
use crate::game::engine::PossessedActor;
use crate::game::grid::Grids;
use crate::game::medical::{is_downed, Treating};
use crate::game::pawn_orders::{GraceWait, OrderQueue};
use crate::game::test_room::Crew;
use crate::game::world::{Piloting, WorkingOn};

/// Give jobs to the free among `people` (in `PersistId` order).
pub(crate) fn assign(world: &mut World, grids: &Grids, people: &[Entity]) {
    promote_ready(world, grids);
    let mut free: Vec<Entity> = people
        .iter()
        .copied()
        .filter(|&who| is_free(world, who))
        .collect();
    // The board's searches are for nothing with nobody to take a job.
    if free.is_empty() {
        return;
    }
    let jobs = open_jobs(world, grids);
    for job in jobs {
        let best = free
            .iter()
            .enumerate()
            .filter_map(|(i, &who)| Some((job_cost(world, grids, who, &job)?, i)))
            .min();
        if let Some((_, i)) = best {
            let who = free.remove(i);
            world.entity_mut(who).insert(JobAssignment::new(job));
        }
        if free.is_empty() {
            break;
        }
    }
    // Last, tidying, for whoever is still free.
    for job in super::tidy::tidy_jobs(world, grids, free.len()) {
        let best = free
            .iter()
            .enumerate()
            .filter_map(|(i, &who)| Some((job_cost(world, grids, who, &job)?, i)))
            .min();
        if let Some((_, i)) = best {
            let who = free.remove(i);
            world.entity_mut(who).insert(JobAssignment::new(job));
        }
    }
}

/// Whether `who` is crew free to take a job: up, not possessed, with no
/// orders or wait after them, no job, and not busy at a site, a patient, a
/// helm or a fight.
pub(crate) fn is_free(world: &World, who: Entity) -> bool {
    let possessed = world.get_resource::<PossessedActor>().and_then(|p| p.0);
    let Some(person) = world.get_entity(who) else {
        return false;
    };
    person.contains::<Crew>()
        && possessed != Some(who)
        && !is_downed(world, who)
        && !person.contains::<OrderQueue>()
        && !person.contains::<GraceWait>()
        && !person.contains::<JobAssignment>()
        && !person.contains::<WorkingOn>()
        && !person.contains::<Treating>()
        && !person.contains::<Piloting>()
        && !person.contains::<crate::game::ai::Engaged>()
}
