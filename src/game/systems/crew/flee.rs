//! Keeping out of air that hurts: crew breathe from their tank where the
//! air is bad, and get out of a tile that would hurt them as they are
//! dressed ([`is_hazard_tile`]). Below the possessed person's control and
//! the player's orders, above jobs and the routine (`crew_plan_system`).

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::defs::Defs;
use crate::game::grid::Grids;
use crate::game::medical::hazard::{
    done_with_internals, is_hazard_tile, wants_internals, HazardCheck,
};
use crate::game::medical::Body;
use crate::game::orders::give_next_tick;
use crate::game::pathfinding::find_nearest_across;
use crate::game::routine::REPLAN_DELAY_TICKS;
use crate::game::schedule::TickCount;
use crate::game::world::{Path, PersistId, PlayerCommand, Position, Routine, TileState};

/// The most places a search for safe air looks at: a big hazard (a
/// level open to space) gives up soon rather than slowing every tick.
pub const FLEE_SEARCH_NODES: usize = 2_000;

/// Ticks someone waits before searching again when there is no good air
/// in reach, or planning again when their way led into bad air: longer
/// than a routine's replan wait, since bad air seldom clears soon, and
/// each search looks at up to [`FLEE_SEARCH_NODES`] places.
pub const FLEE_RETRY_TICKS: u32 = 4 * REPLAN_DELAY_TICKS;

/// Turn `who`'s internals on where the air would not give them a good
/// breath and they can breathe from a tank, and off again once the air
/// does them no harm without it, so the tank lasts. `medical_system`
/// carries it out later this tick.
pub(super) fn mind_internals(world: &mut World, grids: &Grids, who: Entity) {
    let Some(&at) = world.get::<Position>(who) else {
        return;
    };
    if wants_internals(world, grids, who, at) || done_with_internals(world, grids, who, at) {
        give_next_tick(world, who, [PlayerCommand::ToggleInternals]);
    }
}

/// Keep `who` out of air that hurts them. Returns whether this took their
/// tick, so their job and routine wait:
/// - On a hazard tile (not a door: see [`stop_at_the_edge`]), they drop their job ([`crate::game::jobs::abort`]:
///   a stack they were bringing is set aside no longer) and walk to the
///   nearest safe tile; with none in reach, they search again only after
///   [`FLEE_RETRY_TICKS`] (someone with no routine: every
///   [`REPLAN_DELAY_TICKS`], at a tick of their own).
/// - On a safe tile, a path whose next step is a hazard is dropped, with
///   their job, and they wait before planning again.
///
/// Only for those with a body: nothing else is hurt by the air.
pub(super) fn flee(world: &mut World, grids: &Grids, who: Entity) -> bool {
    if world.get::<Body>(who).is_none() {
        return false;
    }
    let Some(&here) = world.get::<Position>(who) else {
        return false;
    };
    if is_door(grids, world.resource::<Defs>(), here) || !is_hazard_tile(world, grids, who, here) {
        return stop_at_the_edge(world, grids, who);
    }
    crate::game::jobs::abort(world, who);
    let path = world
        .get::<Path>(who)
        .map(|p| p.0.clone())
        .unwrap_or_default();
    if path
        .last()
        .is_some_and(|&end| !is_hazard_tile(world, grids, who, end))
    {
        return true;
    }
    if !may_search(world, who) {
        return true;
    }
    let defs = world.resource::<Defs>();
    let check = HazardCheck::new(world, who);
    let way = find_nearest_across(grids, defs, here, FLEE_SEARCH_NODES, |p| {
        !check.at(grids, p)
    });
    match way.filter(|w| !w.is_empty()) {
        Some(way) => set_path(world, who, way),
        None => {
            set_path(world, who, Vec::new());
            wait_to_search(world, who, FLEE_RETRY_TICKS);
        }
    }
    true
}

/// On safe ground: drop a path (and the job it is for) whose next step is
/// a hazard, and wait before planning again. Returns whether it did. A
/// door is judged by the step past it: a closed one holds no air of its
/// own, and one just opened has had none come in yet.
fn stop_at_the_edge(world: &mut World, grids: &Grids, who: Entity) -> bool {
    let defs = world.resource::<Defs>();
    let next = world.get::<Path>(who).and_then(|p| {
        let mut steps = p.0.iter().copied();
        steps.find(|&step| !is_door(grids, defs, step))
    });
    if !next.is_some_and(|n| is_hazard_tile(world, grids, who, n)) {
        return false;
    }
    crate::game::jobs::abort(world, who);
    set_path(world, who, Vec::new());
    wait_to_search(world, who, FLEE_RETRY_TICKS);
    true
}

/// Whether `at` is a door, open or closed, or the airlock of a docked port or
/// between two sides with safe air: a way through, where nobody stays. (An
/// airlock just unsealed has no air of its own either; it fills from both
/// sides.)
pub(crate) fn is_door(grids: &Grids, defs: &Defs, at: Position) -> bool {
    let Some(level) = grids.get(at.grid).and_then(|g| g.level(at.z)) else {
        return false;
    };
    match level.tile_map.state(at.x, at.y) {
        Some(TileState::Door { .. }) => true,
        Some(TileState::Airlock { .. }) => {
            grids.docks.link_at(at).is_some() || crate::game::airlock::safe_inside(grids, defs, at)
        }
        _ => false,
    }
}

fn set_path(world: &mut World, who: Entity, way: Vec<Position>) {
    if let Some(mut path) = world.get_mut::<Path>(who) {
        path.0 = way;
    }
}

/// Whether `who` may search for a way now. Someone with a routine waits
/// out its replan delay (counting it down); anyone else searches every
/// [`REPLAN_DELAY_TICKS`] ticks, at a tick their `PersistId` picks.
pub(crate) fn may_search(world: &mut World, who: Entity) -> bool {
    if let Some(mut routine) = world.get_mut::<Routine>(who) {
        if routine.replan_ticks_left > 0 {
            routine.replan_ticks_left -= 1;
            return false;
        }
        return true;
    }
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    let id = world.get::<PersistId>(who).map_or(0, |p| p.0);
    (tick + id).is_multiple_of(u64::from(REPLAN_DELAY_TICKS))
}

/// Make `who` wait `ticks` before searching or planning again.
pub(crate) fn wait_to_search(world: &mut World, who: Entity, ticks: u32) {
    if let Some(mut routine) = world.get_mut::<Routine>(who) {
        routine.replan_ticks_left = ticks;
    }
}
