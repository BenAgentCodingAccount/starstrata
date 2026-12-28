//! The hungry eat (`docs/design/food.md`): a job of their own, handed out
//! before the board's. They fetch one of the best food there is and eat
//! it where they stand; still hungry, they go for another.

use std::collections::BTreeSet;

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::board::SUPPLY_LOOK_TICKS;
use super::bodies::on_bodies;
use super::stacks::nearest_stack;
use super::{abort, can_take_job, JobAssignment, JobKind, JobStage, Load};
use crate::game::equipment::carried;
use crate::game::grid::Grids;
use crate::game::medical::hunger::{appetite, food_def, Appetite};
use crate::game::medical::{treatment, BodyPart, Treating};
use crate::game::mood::breakdown::{self, BreakKind};
use crate::game::pawn_orders::steps_to;
use crate::game::schedule::TickCount;
use crate::game::world::{PersistId, Position};
use crate::game::Defs;

/// Send the hungry among `people` to eat, those with nothing to do and
/// those only watching a console; whoever goes is taken off `free`. Looks
/// for food as often as for other supplies.
pub(super) fn assign(world: &mut World, grids: &Grids, people: &[Entity], free: &mut Vec<Entity>) {
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    if !tick.is_multiple_of(SUPPLY_LOOK_TICKS) {
        return;
    }
    for &who in people {
        if appetite(world, who) < Appetite::Hungry {
            continue;
        }
        let watching = world
            .get::<JobAssignment>(who)
            .is_some_and(|a| matches!(a.job, JobKind::ManSensors { .. }));
        if !free.contains(&who) && !watching {
            continue;
        }
        let Some((load, stage)) = meal_for(world, grids, who) else {
            if let Some(job) = off_the_dead(world, grids, who).filter(|_| !watching) {
                free.retain(|&f| f != who);
                world.entity_mut(who).insert(JobAssignment::new(job));
            }
            continue;
        };
        if watching {
            abort(world, who);
        }
        let job = JobKind::Eat { load };
        if stage == JobStage::Fetch && !can_take_job(world, grids, who, &job) {
            continue;
        }
        free.retain(|&f| f != who);
        let assignment = JobAssignment {
            stage,
            ..JobAssignment::new(job)
        };
        world.entity_mut(who).insert(assignment);
    }
}

/// Whether `who` eats, hungry or not.
fn is_bingeing(world: &World, who: Entity) -> bool {
    let broken = breakdown::breakdown(world, who);
    broken.is_some_and(|b| b.kind == BreakKind::Binge) && breakdown::is_broken(world, who)
}

/// `who`, broken down and on a binge, goes for the best food there is a way
/// to. Looks as often as for other supplies.
pub(crate) fn binge(world: &mut World, grids: &Grids, who: Entity) {
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    if !tick.is_multiple_of(SUPPLY_LOOK_TICKS) {
        return;
    }
    let Some((load, stage)) = meal_for(world, grids, who) else {
        return;
    };
    let way = world.get::<Position>(who).and_then(|&here| {
        let defs = world.resource::<Defs>();
        steps_to(defs, grids, here, load.source, false)
    });
    if stage == JobStage::Fetch && way.is_none() {
        return;
    }
    let assignment = JobAssignment {
        stage,
        ..JobAssignment::new(JobKind::Eat { load })
    };
    world.entity_mut(who).insert(assignment);
}

/// What `who` would eat: food they carry, else some there is.
fn meal_for(world: &World, grids: &Grids, who: Entity) -> Option<(Load, JobStage)> {
    let here = *world.get::<Position>(who)?;
    let load = |source, item| Load {
        source,
        item,
        count: 1,
    };
    let mut carried = carried::carried(world, who)
        .into_iter()
        .filter(|c| food_def(world, c.item).is_some());
    if let Some(id) = carried.find_map(|c| world.get::<PersistId>(c.item)) {
        return Some((load(here, id.0), JobStage::Work));
    }
    let defs = world.resource::<Defs>();
    let taste = |kind: u16| Some(defs.item(kind)?.food.as_ref()?.taste);
    // The best there is, the nearest of it; the starving take anything.
    let any = |world, grids| nearest_stack(world, grids, |k| taste(k).is_some(), here);
    let (source, item) = if appetite(world, who) >= Appetite::Starving {
        any(world, grids)?
    } else {
        let tastes: BTreeSet<u8> = defs.items.iter().filter_map(|i| taste(i.id)).collect();
        let mut best = tastes.into_iter().rev();
        best.find_map(|t| nearest_stack(world, grids, |k| taste(k) == Some(t), here))?
    };
    Some((load(source, item), JobStage::Fetch))
}

/// With no food anywhere, the starving take some off the dead.
fn off_the_dead(world: &World, grids: &Grids, who: Entity) -> Option<JobKind> {
    if appetite(world, who) < Appetite::Starving {
        return None;
    }
    let job = on_bodies(world, grids, |item| food_def(world, item).is_some())?;
    can_take_job(world, grids, who, &job).then_some(job)
}

/// A tick of eating the carried `item`: begin, wait, and once it is eaten
/// (or can't be) the job is over. Broken off by a step aside, they begin
/// again.
pub(super) fn eat(world: &mut World, who: Entity, item: u64) {
    if world.get::<Treating>(who).is_some_and(|t| t.item == item) {
        return;
    }
    let begun = carried::find_by_id(world, who, item).is_some()
        && (appetite(world, who) >= Appetite::Hungry || is_bingeing(world, who))
        && treatment::start(world, who, item, BodyPart::Chest, None).is_ok();
    if !begun {
        abort(world, who);
    }
}
