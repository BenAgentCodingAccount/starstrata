//! The player's crew put out fires on the player's grids, before all other
//! work (`docs/design/fire.md`): each fetches an extinguisher, goes as near
//! as the heat and the air allow, and sprays until nothing burns that they
//! can get to.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::board::SUPPLY_LOOK_TICKS;
use super::care::{can_be_sent, is_caring};
use super::stacks::nearest_item;
use super::{abort, hurt_by_air, JobAssignment, JobKind, JobStage, Load};
use crate::game::allegiance::allegiance_of;
use crate::game::defs::Defs;
use crate::game::fire::extinguish::{extinguisher_of, is_extinguisher, on_players_grids, reaches};
use crate::game::grid::Grids;
use crate::game::medical::hazard::HazardCheck;
use crate::game::medical::is_lying;
use crate::game::orders::give_next_tick;
use crate::game::pathfinding::{find_nearest_across, MAX_SEARCH_NODES};
use crate::game::pawn_orders::steps_to;
use crate::game::persist_index::by_id;
use crate::game::schedule::TickCount;
use crate::game::world::{Path, PersistId, PlayerCommand, Position, WorkingOn};

fn tick(world: &World) -> u64 {
    world.get_resource::<TickCount>().map_or(0, |t| t.0)
}

/// Send as many of the player's `people` as the fires take, from whatever
/// else they do; whoever goes is taken off `free`. Looks as often as for
/// supplies.
pub(super) fn assign(world: &mut World, grids: &Grids, people: &[Entity], free: &mut Vec<Entity>) {
    if !tick(world).is_multiple_of(SUPPLY_LOOK_TICKS) {
        return;
    }
    let fires = on_players_grids(world, grids);
    if fires.is_empty() {
        return;
    }
    let each = usize::from(world.resource::<Defs>().fire.extinguisher.fires_each);
    let at_it = people
        .iter()
        .filter(|&&who| is_fighting(world, who))
        .count();
    for _ in at_it..fires.len().div_ceil(each) {
        let Some((who, load, stage)) = next(world, grids, people, &fires) else {
            return;
        };
        abort(world, who);
        free.retain(|&f| f != who);
        let job = JobAssignment {
            stage,
            ..JobAssignment::new(JobKind::FightFire { load })
        };
        world.entity_mut(who).remove::<WorkingOn>().insert(job);
    }
}

fn is_fighting(world: &World, who: Entity) -> bool {
    let job = world.get::<JobAssignment>(who).map(|a| a.job);
    matches!(job, Some(JobKind::FightFire { .. }))
}

/// Who goes next, and with which extinguisher: whoever is there soonest.
fn next(
    world: &World,
    grids: &Grids,
    people: &[Entity],
    fires: &[Position],
) -> Option<(Entity, Load, JobStage)> {
    let able = |&who: &Entity| {
        let here = world.get::<Position>(who).copied();
        allegiance_of(world, who).is_player()
            && can_be_sent(world, who)
            && !is_fighting(world, who)
            && !is_caring(world, who)
            && !is_lying(world, who)
            && here.is_some_and(|here| !hurt_by_air(world, grids, who, here))
    };
    let mut best: Option<(usize, Entity, Load, JobStage)> = None;
    for who in people.iter().copied().filter(able) {
        let Some((cost, load, stage)) = tool_for(world, grids, who, people) else {
            continue;
        };
        // From there to the fire too.
        let defs = world.resource::<Defs>();
        let Some(on) = steps_to(defs, grids, load.source, fires[0], false) else {
            continue;
        };
        let cost = cost + on;
        if best.as_ref().is_some_and(|b| b.0 <= cost) || spot(world, grids, who, fires).is_none() {
            continue;
        }
        best = Some((cost, who, load, stage));
    }
    best.map(|(_, who, load, stage)| (who, load, stage))
}

/// The extinguisher `who` would use, and how many steps off it is: theirs,
/// else the nearest that nobody else goes for.
fn tool_for(
    world: &World,
    grids: &Grids,
    who: Entity,
    people: &[Entity],
) -> Option<(usize, Load, JobStage)> {
    let here = *world.get::<Position>(who)?;
    let load = |source, item| Load {
        source,
        item,
        count: 1,
    };
    if let Some(own) = extinguisher_of(world, who) {
        let id = world.get::<PersistId>(own)?.0;
        return Some((0, load(here, id), JobStage::Work));
    }
    let jobs = people.iter().filter_map(|&p| world.get::<JobAssignment>(p));
    let taken: Vec<u64> = jobs
        .filter_map(|a| match a.job {
            JobKind::FightFire { load } => Some(load.item),
            _ => None,
        })
        .collect();
    let wanted = |item: Entity| {
        is_extinguisher(world, item)
            && world
                .get::<PersistId>(item)
                .is_some_and(|id| !taken.contains(&id.0))
    };
    let (source, item) = nearest_item(world, grids, wanted, here)?;
    let steps = steps_to(world.resource::<Defs>(), grids, here, source, false)?;
    (!hurt_by_air(world, grids, who, source)).then_some((
        steps,
        load(source, item),
        JobStage::Fetch,
    ))
}

/// The way to the nearest place `who` can spray one of the `fires` from
/// without harm: empty when they stand there. `None` with no such place.
fn spot(world: &World, grids: &Grids, who: Entity, fires: &[Position]) -> Option<Vec<Position>> {
    let here = *world.get::<Position>(who)?;
    let check = HazardCheck::new(world, who);
    let good = |at: Position| {
        fires.iter().any(|&fire| reaches(world, grids, at, fire)) && !check.at(grids, at)
    };
    if good(here) {
        return Some(Vec::new());
    }
    find_nearest_across(
        grids,
        world.resource::<Defs>(),
        here,
        MAX_SEARCH_NODES,
        good,
    )
}

/// A tick of `who` fighting fires with the extinguisher `item`: spray what
/// is in reach, else walk to where something is. Over once nothing burns, or
/// they can get at nothing that does.
pub(super) fn fight(world: &mut World, grids: &Grids, who: Entity, item: u64) {
    let carried = by_id(world, item).is_some_and(|_| extinguisher_of(world, who).is_some());
    let fires = on_players_grids(world, grids);
    let Some(&here) = world.get::<Position>(who) else {
        return;
    };
    if !carried || fires.is_empty() {
        return abort(world, who);
    }
    let away = |to: &Position| (here.x.abs_diff(to.x).max(here.y.abs_diff(to.y)), *to);
    let in_reach = fires.iter().copied();
    let in_reach = in_reach.filter(|&to| reaches(world, grids, here, to));
    if let Some(to) = in_reach.min_by_key(|to| {
        let (d, p) = away(to);
        (d, p.y, p.x)
    }) {
        set_path(world, who, Vec::new());
        let every = u64::from(world.resource::<Defs>().fire.extinguisher.spray_every);
        let own = world.get::<PersistId>(who).map_or(0, |p| p.0);
        if (tick(world) + own).is_multiple_of(every) {
            let off = |a: u16, b: u16| (i32::from(a) - i32::from(b)) as i8;
            let (dx, dy) = (off(to.x, here.x), off(to.y, here.y));
            give_next_tick(world, who, [PlayerCommand::Spray { dx, dy }]);
        }
        return;
    }
    let end = world.get::<Path>(who).and_then(|p| p.0.last().copied());
    if end.is_some_and(|end| fires.iter().any(|&fire| reaches(world, grids, end, fire))) {
        return;
    }
    match spot(world, grids, who, &fires) {
        Some(way) => set_path(world, who, way),
        None => abort(world, who),
    }
}

fn set_path(world: &mut World, who: Entity, way: Vec<Position>) {
    world.entity_mut(who).insert(Path(way));
}
