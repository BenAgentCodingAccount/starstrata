//! Carrying out a job a tick at a time: a haul is a pick-up then a
//! put-down, site work is a build order, each walked to and done as a pawn
//! order would be ([`run`]).

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::{
    abort, blueprint_by_id, by_id, JobAssignment, JobKind, JobStage, Load, CARER_OWNER,
    EATER_OWNER, FABRICATOR_OWNER, REFINERY_OWNER, STOCKED_OWNER,
};
use crate::game::activity::build;
use crate::game::activity::other::supplied;
use crate::game::blueprint::{is_in_staging_range, wants};
use crate::game::construction::ConstructionSite;
use crate::game::crafting::Ware;
use crate::game::equipment::{carried, rules};
use crate::game::fabricator;
use crate::game::grid::Grids;
use crate::game::items::split_item_stack;
use crate::game::pawn_orders::{at_stand, run, Holder, PawnOrder};
use crate::game::power::fuel::fuel_of;
use crate::game::refining;
use crate::game::reservations::{delivered, reserve, ReservedFor};
use crate::game::stocking;
use crate::game::world::{Item, PersistId, Position};

/// A tick of `who`'s job. Returns whether they have one (still, or just
/// finished it this tick), so the routine stays out of it.
pub(crate) fn work(world: &mut World, grids: &Grids, who: Entity) -> bool {
    let Some(assignment) = world.get::<JobAssignment>(who).copied() else {
        return super::outside::holds(world, who);
    };
    if let (JobKind::Eat { load }, JobStage::Deliver | JobStage::Work) =
        (assignment.job, assignment.stage)
    {
        super::meals::eat(world, who, load.item);
        return true;
    }
    match (assignment.job, assignment.stage) {
        (JobKind::Treat { patient, .. }, JobStage::Deliver | JobStage::Work) => {
            super::care::tend(world, grids, who, patient);
            return true;
        }
        (JobKind::FightFire { load }, JobStage::Deliver | JobStage::Work) => {
            super::firefight::fight(world, grids, who, load.item);
            return true;
        }
        (JobKind::Arm { load }, JobStage::Deliver | JobStage::Work) => {
            if super::arms::is_wanted(world, who) {
                super::arms::take_up(world, grids, who, load.item);
            } else {
                super::outside::put_on(world, grids, who, load.item);
            }
            return true;
        }
        (JobKind::CarryToBed { patient, bed }, _) => {
            super::care::carry(world, grids, who, patient, bed);
            return true;
        }
        (JobKind::Body { body, deed, .. }, _) => {
            super::bodies::work(world, grids, who, body, deed);
            return true;
        }
        (JobKind::LieDown { bed }, _) => {
            super::care::lie(world, grids, who, bed);
            return true;
        }
        _ => {}
    }
    let Some(order) = order_for(world, grids, who, &assignment) else {
        abort(world, who);
        return false;
    };
    let starting_fetch = assignment.stage == JobStage::Fetch && !assignment.acted;
    if starting_fetch && at_stand(world, grids, who, &order) && !claim_part(world, grids, who) {
        abort(world, who);
        return false;
    }
    // Claiming may have split the stack: the order names the part now.
    let Some(assignment) = world.get::<JobAssignment>(who).copied() else {
        return false;
    };
    let Some(order) = order_for(world, grids, who, &assignment) else {
        abort(world, who);
        return false;
    };
    run(world, grids, who, order, assignment.acted, Holder::Job);
    true
}

/// The pawn order for the stage `who` is at, or `None` when the job can't
/// go on: its blueprint or site is gone, or the stack to fetch was taken.
fn order_for(
    world: &World,
    grids: &Grids,
    who: Entity,
    assignment: &JobAssignment,
) -> Option<PawnOrder> {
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
        (
            JobKind::HaulToStockpile {
                item,
                source,
                target,
                ..
            },
            stage,
        ) => super::tidy::order(world, who, (item, source, target), stage),
        (
            JobKind::RefineOre {
                refinery,
                load: Some(load),
            },
            JobStage::Fetch,
        ) => {
            let claim = world.get::<ReservedFor>(by_id(world, load.item)?);
            let me = world.get::<PersistId>(who).map(|p| p.0);
            let free = claim.is_none_or(|c| c.owner == REFINERY_OWNER && c.hauler == me);
            let open = refining::is_empty(grids, refinery) && free;
            open.then_some(PawnOrder::PickUp {
                item: load.item,
                from: load.source,
            })
        }
        (JobKind::RefineOre { refinery, load }, _) => Some(PawnOrder::Refine {
            item: load.map(|l| l.item),
            at: refinery,
        }),
        // Told to make something else meanwhile, it takes this no more.
        (JobKind::Fabricate { fabricator, load }, stage) => {
            if let Some(load) = load.filter(|_| !assignment.acted) {
                let item = by_id(world, load.item)?;
                let me = world.get::<PersistId>(who).map(|p| p.0);
                let claim = world.get::<ReservedFor>(item);
                let ours = claim.is_none_or(|c| c.owner == FABRICATOR_OWNER && c.hauler == me);
                if !ours || fabricator::takes(world, grids, fabricator, item) == 0 {
                    return None;
                }
                if stage == JobStage::Fetch {
                    return Some(PawnOrder::PickUp {
                        item: load.item,
                        from: load.source,
                    });
                }
            }
            Some(match stage {
                JobStage::Fetch => PawnOrder::PickUp {
                    item: load?.item,
                    from: load?.source,
                },
                _ => PawnOrder::Fabricate {
                    item: load.map(|l| l.item),
                    at: fabricator,
                },
            })
        }
        (JobKind::Stock { at, load }, stage) => {
            let item = by_id(world, load.item)?;
            if stage != JobStage::Fetch {
                let item = load.item;
                return Some(PawnOrder::Stock { item, at });
            }
            let me = world.get::<PersistId>(who).map(|p| p.0);
            let claim = world.get::<ReservedFor>(item);
            let free = claim.is_none_or(|c| c.owner == STOCKED_OWNER && c.hauler == me);
            let kind = world.get::<Item>(item)?.item_type_id;
            let room = stocking::takes(world.resource(), grids, at, kind);
            (free && room > 0).then_some(PawnOrder::PickUp {
                item: load.item,
                from: load.source,
            })
        }
        // Eating it is no order ([`super::meals::eat`]), nor is treating
        // someone with it ([`super::care`]).
        (
            JobKind::Eat { load }
            | JobKind::FightFire { load }
            | JobKind::Arm { load }
            | JobKind::Treat { load, .. },
            _,
        ) => {
            let me = world.get::<PersistId>(who).map(|p| p.0);
            let claim = world.get::<ReservedFor>(by_id(world, load.item)?);
            let owner = assignment.job.fetches()?.0;
            let free = claim.is_none_or(|c| c.owner == owner && c.hauler == me);
            free.then_some(PawnOrder::PickUp {
                item: load.item,
                from: load.source,
            })
        }
        (JobKind::CarryToBed { .. } | JobKind::Body { .. } | JobKind::LieDown { .. }, _) => None,
        (JobKind::TakeOff { body, item, at }, _) => Some(PawnOrder::Loot {
            who: body,
            item: Some(item),
            at,
        }),
        (JobKind::ManSensors { console }, _) => Some(PawnOrder::ManSensors(console)),
        (JobKind::Farm { tray }, _) => Some(PawnOrder::Farm(tray)),
        (JobKind::WorkSite { site, at }, _) => {
            let site = world.get::<ConstructionSite>(by_id(world, site)?)?;
            Some(PawnOrder::Build {
                action: site.action,
                at,
            })
        }
        (
            JobKind::RefuelReactor {
                reactor,
                source,
                source_item,
                ..
            },
            JobStage::Fetch,
        ) => {
            fuel_of(world, by_id(world, reactor)?)?;
            let claim = world.get::<ReservedFor>(by_id(world, source_item)?);
            let me = world.get::<PersistId>(who).map(|p| p.0);
            let free = claim.is_none_or(|c| c.owner == reactor && c.hauler == me);
            free.then_some(PawnOrder::PickUp {
                item: source_item,
                from: source,
            })
        }
        (
            JobKind::RefuelReactor {
                reactor,
                at,
                source_item,
                ..
            },
            _,
        ) => {
            fuel_of(world, by_id(world, reactor)?)?;
            Some(PawnOrder::Refuel {
                item: source_item,
                at,
            })
        }
    }
}

/// How many of `item_type` the job's owner still wants fetched: what its
/// blueprint lacks that nobody brings, or the whole items of fuel the
/// reactor has room for.
fn wanted(world: &World, grids: &Grids, job: &JobKind) -> u16 {
    match *job {
        JobKind::HaulToBlueprint {
            blueprint,
            source_item,
            ..
        } => {
            let bp = blueprint_by_id(world, blueprint).map(|(bp, _)| bp);
            let item = by_id(world, source_item).and_then(|i| world.get::<Item>(i));
            let both = bp.zip(item);
            both.map_or(0, |(bp, item)| wants(world, bp, Ware::of(item)))
        }
        JobKind::RefuelReactor { reactor, .. } => by_id(world, reactor)
            .and_then(|r| fuel_of(world, r))
            .map_or(0, |(left, def)| {
                let room = def.capacity.saturating_sub(left) / def.per_item;
                u16::try_from(room).unwrap_or(u16::MAX)
            }),
        JobKind::HaulToStockpile { item, target, .. } => super::tidy::wanted(world, item, target),
        JobKind::RefineOre { refinery, load } => {
            let item = load.and_then(|l| by_id(world, l.item));
            item.map_or(0, |i| refining::takes(world, grids, refinery, i))
        }
        JobKind::Fabricate { fabricator, load } => {
            let item = load.and_then(|l| by_id(world, l.item));
            item.map_or(0, |i| fabricator::takes(world, grids, fabricator, i))
        }
        JobKind::Stock { at, load } => {
            let item = by_id(world, load.item).and_then(|i| world.get::<Item>(i));
            item.map_or(0, |i| {
                stocking::takes(world.resource(), grids, at, i.item_type_id)
            })
        }
        JobKind::Eat { load }
        | JobKind::FightFire { load }
        | JobKind::Arm { load }
        | JobKind::Treat { load, .. } => load.count,
        JobKind::WorkSite { .. }
        | JobKind::ManSensors { .. }
        | JobKind::Farm { .. }
        | JobKind::CarryToBed { .. }
        | JobKind::Body { .. }
        | JobKind::TakeOff { .. }
        | JobKind::LieDown { .. } => 0,
    }
}

/// `who` stands at the stack: split off what the blueprint still needs
/// (as much as they can carry, and the stack has) and claim it for the
/// blueprint, with them as its hauler. The job names the part from now on.
/// Already claimed by them, there is nothing to do. False when nothing can
/// be claimed.
fn claim_part(world: &mut World, grids: &Grids, who: Entity) -> bool {
    let Some(mut assignment) = world.get::<JobAssignment>(who).copied() else {
        return false;
    };
    let wanted = wanted(world, grids, &assignment.job);
    let (owner, (count, source_item)) = match assignment.job {
        JobKind::HaulToBlueprint {
            blueprint,
            ref mut count,
            ref mut source_item,
            ..
        } => (blueprint, (count, source_item)),
        JobKind::RefuelReactor {
            reactor,
            ref mut count,
            ref mut source_item,
            ..
        } => (reactor, (count, source_item)),
        JobKind::HaulToStockpile {
            item: ref mut source_item,
            ref mut count,
            ..
        } => (super::STOCKPILE_OWNER, (count, source_item)),
        JobKind::RefineOre {
            load: Some(ref mut load),
            ..
        } => (REFINERY_OWNER, (&mut load.count, &mut load.item)),
        JobKind::Fabricate {
            load: Some(ref mut load),
            ..
        } => (FABRICATOR_OWNER, (&mut load.count, &mut load.item)),
        JobKind::Stock { ref mut load, .. } => (STOCKED_OWNER, (&mut load.count, &mut load.item)),
        JobKind::Eat { ref mut load } => (EATER_OWNER, (&mut load.count, &mut load.item)),
        JobKind::Treat { ref mut load, .. } => (CARER_OWNER, (&mut load.count, &mut load.item)),
        JobKind::Arm { ref mut load } => (super::ARMING_OWNER, (&mut load.count, &mut load.item)),
        JobKind::FightFire { ref mut load } => {
            (super::FIREFIGHTER_OWNER, (&mut load.count, &mut load.item))
        }
        JobKind::WorkSite { .. }
        | JobKind::ManSensors { .. }
        | JobKind::Farm { .. }
        | JobKind::CarryToBed { .. }
        | JobKind::Body { .. }
        | JobKind::TakeOff { .. }
        | JobKind::LieDown { .. }
        | JobKind::RefineOre { load: None, .. }
        | JobKind::Fabricate { load: None, .. } => return false,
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
    let stack = world.get::<Item>(item).map_or(0, |i| i.stack_count);
    let take = wanted.min(stack).min(carry_room(world, who, item));
    let Some(part) = split_item_stack(world, item, take) else {
        return false;
    };
    if !reserve(world, part, owner, Some(me)) {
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
        (
            JobKind::HaulToBlueprint { source_item, .. }
            | JobKind::RefuelReactor { source_item, .. }
            | JobKind::HaulToStockpile {
                item: source_item, ..
            }
            | JobKind::Eat {
                load: Load {
                    item: source_item, ..
                },
            }
            | JobKind::FightFire {
                load: Load {
                    item: source_item, ..
                },
            }
            | JobKind::Arm {
                load: Load {
                    item: source_item, ..
                },
            }
            | JobKind::Treat {
                load: Load {
                    item: source_item, ..
                },
                ..
            }
            | JobKind::Stock {
                load: Load {
                    item: source_item, ..
                },
                ..
            }
            | JobKind::RefineOre {
                load: Some(Load {
                    item: source_item, ..
                }),
                ..
            }
            | JobKind::Fabricate {
                load: Some(Load {
                    item: source_item, ..
                }),
                ..
            },
            JobStage::Fetch,
        ) => {
            if let Some(stack) = carried::find_by_id(world, who, source_item) {
                let hauled = match assignment.job {
                    JobKind::HaulToStockpile { source, target, .. } => Some((source, target)),
                    JobKind::RefineOre { refinery: at, load }
                    | JobKind::Fabricate {
                        fabricator: at,
                        load,
                    } => load.map(|l| (l.source, at)),
                    JobKind::Stock { at, load } => Some((load.source, at)),
                    _ => None,
                };
                if let Some((source, _)) = hauled.filter(|(from, to)| from.grid != to.grid) {
                    crate::game::activity::other::unloading(world, who, stack.item, source);
                }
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
            let planned = blueprint_by_id(world, blueprint);
            let bp_at = planned.map(|(_, at)| at);
            match (item, at, bp_at) {
                (Some(item), Some(at), Some(bp_at)) if is_in_staging_range(at, bp_at) => {
                    let action = planned
                        .and_then(|(b, _)| world.get::<crate::game::blueprint::Blueprint>(b));
                    let label = action.map_or("the work".to_string(), |b| {
                        build::planned(world.resource(), b.action)
                    });
                    supplied(world, who, item, &label);
                    delivered(world, item);
                    world.entity_mut(who).remove::<JobAssignment>();
                }
                _ => abort(world, who),
            }
        }
        (
            JobKind::WorkSite { .. }
            | JobKind::ManSensors { .. }
            | JobKind::Farm { .. }
            | JobKind::CarryToBed { .. }
            | JobKind::Body { .. }
            | JobKind::LieDown { .. }
            | JobKind::RefineOre { load: None, .. }
            | JobKind::Fabricate { load: None, .. },
            _,
        ) => {
            world.entity_mut(who).remove::<JobAssignment>();
        }
        (JobKind::TakeOff { item, .. }, _) => super::bodies::taken_off(world, who, item),
        (JobKind::HaulToStockpile { .. }, _) => super::tidy::delivered(world, who, assignment),
        // Loaded, it is gone from their hands; still carried, it wasn't.
        (
            JobKind::RefuelReactor { source_item, .. }
            | JobKind::Eat {
                load: Load {
                    item: source_item, ..
                },
            }
            | JobKind::FightFire {
                load: Load {
                    item: source_item, ..
                },
            }
            | JobKind::Arm {
                load: Load {
                    item: source_item, ..
                },
            }
            | JobKind::Treat {
                load: Load {
                    item: source_item, ..
                },
                ..
            }
            | JobKind::Stock {
                load: Load {
                    item: source_item, ..
                },
                ..
            }
            | JobKind::RefineOre {
                load: Some(Load {
                    item: source_item, ..
                }),
                ..
            }
            | JobKind::Fabricate {
                load: Some(Load {
                    item: source_item, ..
                }),
                ..
            },
            _,
        ) => {
            if carried::find_by_id(world, who, source_item).is_some() {
                abort(world, who);
            } else {
                world.entity_mut(who).remove::<JobAssignment>();
            }
        }
    }
}
