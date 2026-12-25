//! The hungry eat (`docs/design/food.md`): a job of their own, handed out
//! before the board's. They fetch one of the nearest food there is and eat
//! it where they stand; still hungry, they go for another.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::board::{nearest_stack, SUPPLY_LOOK_TICKS};
use super::{abort, can_take_job, JobAssignment, JobKind, JobStage, Load};
use crate::game::equipment::carried;
use crate::game::grid::Grids;
use crate::game::medical::hunger::{appetite, food_def, Appetite};
use crate::game::medical::{treatment, BodyPart, Treating};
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

/// What `who` would eat: food they carry, else the nearest there is.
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
    let is_food = |kind: u16| defs.item(kind).is_some_and(|d| d.food.is_some());
    let (source, item) = nearest_stack(world, grids, is_food, here)?;
    Some((load(source, item), JobStage::Fetch))
}

/// A tick of eating the carried `item`: begin, wait, and once it is eaten
/// (or can't be) the job is over. Broken off by a step aside, they begin
/// again.
pub(super) fn eat(world: &mut World, who: Entity, item: u64) {
    if world.get::<Treating>(who).is_some_and(|t| t.item == item) {
        return;
    }
    let begun = carried::find_by_id(world, who, item).is_some()
        && appetite(world, who) >= Appetite::Hungry
        && treatment::start(world, who, item, BodyPart::Chest, None).is_ok();
    if !begun {
        abort(world, who);
    }
}
