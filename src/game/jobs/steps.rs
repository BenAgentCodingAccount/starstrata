//! Carrying out a job a tick at a time: a haul is a pick-up then a
//! put-down, site work is a build order, each walked to and done as a pawn
//! order would be ([`run`]).

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::{abort, blueprint_by_id, by_id, JobAssignment, JobKind, JobStage};
use crate::game::blueprint::{is_in_staging_range, unclaimed_missing};
use crate::game::construction::ConstructionSite;
use crate::game::equipment::{carried, rules};
use crate::game::grid::Grids;
use crate::game::items::split_item_stack;
use crate::game::pawn_orders::{at_stand, run, Holder, PawnOrder};
use crate::game::reservations::{delivered, reserve, ReservedFor};
use crate::game::world::{Item, PersistId, Position};

/// A tick of `who`'s job. Returns whether they have one (still, or just
/// finished it this tick), so the routine stays out of it.
pub(crate) fn work(world: &mut World, grids: &Grids, who: Entity) -> bool {
    let Some(assignment) = world.get::<JobAssignment>(who).copied() else {
        return false;
    };
    let Some(order) = order_for(world, who, &assignment) else {
        abort(world, who);
        return false;
    };
    let starting_fetch = assignment.stage == JobStage::Fetch && !assignment.acted;
    if starting_fetch && at_stand(world, grids, who, &order) && !claim_part(world, who) {
        abort(world, who);
        return false;
    }
    // Claiming may have split the stack: the order names the part now.
    let Some(assignment) = world.get::<JobAssignment>(who).copied() else {
        return false;
    };
    let Some(order) = order_for(world, who, &assignment) else {
        abort(world, who);
        return false;
    };
    run(world, grids, who, order, assignment.acted, Holder::Job);
    true
}

/// The pawn order for the stage `who` is at, or `None` when the job can't
/// go on: its blueprint or site is gone, or the stack to fetch was taken.
fn order_for(world: &World, who: Entity, assignment: &JobAssignment) -> Option<PawnOrder> {
    match (assignment.job, assignment.stage) {
        (
            JobKind::HaulToBlueprint {
                blueprint,
                source,
                source_item,
                ..
            },
            JobStage::Fetch,
        ) => {
            blueprint_by_id(world, blueprint)?;
            let claim = world.get::<ReservedFor>(by_id(world, source_item)?);
            let me = world.get::<PersistId>(who).map(|p| p.0);
            let free = claim.is_none_or(|c| c.owner == blueprint && c.hauler == me);
            free.then_some(PawnOrder::PickUp {
                item: source_item,
                from: source,
            })
        }
        (
            JobKind::HaulToBlueprint {
                blueprint,
                source_item,
                target,
                ..
            },
            _,
        ) => {
            blueprint_by_id(world, blueprint)?;
            Some(PawnOrder::Drop {
                item: source_item,
                at: target,
            })
        }
        (JobKind::WorkSite { site, at }, _) => {
            let site = world.get::<ConstructionSite>(by_id(world, site)?)?;
            Some(PawnOrder::Build {
                action: site.action,
                at,
            })
        }
    }
}

/// `who` stands at the stack: split off what the blueprint still needs
/// (as much as they can carry, and the stack has) and claim it for the
/// blueprint, with them as its hauler. The job names the part from now on.
/// Already claimed by them, there is nothing to do. False when nothing can
/// be claimed.
fn claim_part(world: &mut World, who: Entity) -> bool {
    let Some(mut assignment) = world.get::<JobAssignment>(who).copied() else {
        return false;
    };
    let JobKind::HaulToBlueprint {
        blueprint,
        item_type,
        ref mut count,
        ref mut source_item,
        ..
    } = assignment.job
    else {
        return false;
    };
    let (Some(item), Some(me)) = (
        by_id(world, *source_item),
        world.get::<PersistId>(who).map(|p| p.0),
    ) else {
        return false;
    };
    if world.get::<ReservedFor>(item).is_some() {
        return world.get::<ReservedFor>(item).and_then(|c| c.hauler) == Some(me);
    }
    let Some((bp, _)) = blueprint_by_id(world, blueprint) else {
        return false;
    };
    let wanted = unclaimed_missing(world, bp)
        .into_iter()
        .find(|&(kind, _)| kind == item_type)
        .map_or(0, |(_, n)| n);
    let stack = world.get::<Item>(item).map_or(0, |i| i.stack_count);
    let take = wanted.min(stack).min(carry_room(world, who, item));
    let Some(part) = split_item_stack(world, item, take) else {
        return false;
    };
    if !reserve(world, part, blueprint, Some(me)) {
        return false;
    }
    let Some(part_id) = world.get::<PersistId>(part).map(|p| p.0) else {
        return false;
    };
    (*count, *source_item) = (take, part_id);
    world.entity_mut(who).insert(assignment);
    true
}

/// How many of `item` `who` can take in one go: off the floor into hands
/// and bags, or out of a container into the first place it goes.
fn carry_room(world: &World, who: Entity, item: Entity) -> u16 {
    if world.get::<Position>(item).is_some() {
        return rules::pickup_room(world, who, item);
    }
    rules::pickup_place(world, who, item)
        .and_then(|to| rules::can_move(world, who, item, to).ok())
        .unwrap_or(0)
}

/// The stage `who` is at had its commands given.
pub(crate) fn mark_acted(world: &mut World, who: Entity) {
    if let Some(mut assignment) = world.get_mut::<JobAssignment>(who) {
        assignment.acted = true;
    }
}

/// The stage `who` is at is over, or can't be done: on to the next, or the
/// job is done, or let go of.
pub(crate) fn step_done(world: &mut World, who: Entity) {
    let Some(assignment) = world.get::<JobAssignment>(who).copied() else {
        return;
    };
    match (assignment.job, assignment.stage) {
        (JobKind::HaulToBlueprint { source_item, .. }, JobStage::Fetch) => {
            if carried::find_by_id(world, who, source_item).is_some() {
                world.entity_mut(who).insert(JobAssignment {
                    stage: JobStage::Deliver,
                    acted: false,
                    ..assignment
                });
            } else {
                abort(world, who);
            }
        }
        (
            JobKind::HaulToBlueprint {
                blueprint,
                source_item,
                ..
            },
            _,
        ) => {
            let item = by_id(world, source_item);
            let at = item.and_then(|i| world.get::<Position>(i).copied());
            let bp_at = blueprint_by_id(world, blueprint).map(|(_, at)| at);
            match (item, at, bp_at) {
                (Some(item), Some(at), Some(bp_at)) if is_in_staging_range(at, bp_at) => {
                    delivered(world, item);
                    world.entity_mut(who).remove::<JobAssignment>();
                }
                _ => abort(world, who),
            }
        }
        (JobKind::WorkSite { .. }, _) => {
            world.entity_mut(who).remove::<JobAssignment>();
        }
    }
}
