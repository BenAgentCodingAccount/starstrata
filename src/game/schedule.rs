//! The tick schedule: a `bevy_ecs` [`Schedule`] of every tick system in a
//! fixed order (`default_schedule`), and the resources systems share within
//! a tick (the grids, this tick's commands, the tick count).
//!
//! Every system is chained after the one before it and the schedule runs on
//! one thread, so the order is exactly the registration order. That order is
//! part of determinism: changing it changes results (AGENTS.md Rule #4).

use std::collections::VecDeque;

use bevy_ecs::prelude::*;
use bevy_ecs::schedule::{ExecutorKind, ScheduleLabel};

use crate::game::atmosphere::ATMOS_TICK_INTERVAL;
use crate::game::grid::Grids;
use crate::game::lighting::light_system;
use crate::game::systems::{
    atmosphere_system, board_system, cancel_site_system, crew_move_system, crew_plan_system,
    dock_system, face_system, fall_system, flight_system, interact_system, item_system,
    movement_system, place_site_system, power_system, tile_damage_system, work_system,
};
use crate::game::world::PlayerCommand;

/// The label of the tick schedule.
#[derive(ScheduleLabel, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Tick;

/// The default systems, chained in their fixed order. Systems added later
/// ([`crate::game::GameEngine::add_system`]) run after all of them.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct CoreSystems;

/// The number of ticks run so far: during a tick, the ticks before it.
/// The one record of the tick count (saved in `SimState::tick_count`).
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TickCount(pub u64);

/// The commands this tick resolves, front first. Each input system takes
/// only its own kinds off the front; whatever no system took goes back to
/// the engine's queue after the tick.
#[derive(Resource, Debug, Default)]
pub struct TickCommands(pub VecDeque<PlayerCommand>);

/// Run `body` with the grids taken out of `world` for its length: the usual
/// shape of a tick system, which needs both.
pub fn with_grids<R>(world: &mut World, body: impl FnOnce(&mut World, &mut Grids) -> R) -> R {
    world.resource_scope(|world, mut grids: Mut<Grids>| body(world, &mut grids))
}

/// [`with_grids`], also with this tick's commands, for the systems that take
/// player input.
pub fn with_grids_and_commands<R>(
    world: &mut World,
    body: impl FnOnce(&mut World, &mut Grids, &mut VecDeque<PlayerCommand>) -> R,
) -> R {
    world.resource_scope(|world, mut commands: Mut<TickCommands>| {
        with_grids(world, |world, grids| body(world, grids, &mut commands.0))
    })
}

/// A run condition: true on the n-th tick, the 2n-th and so on, whenever
/// `tick + 1` is a multiple of `n` (`n` of 0 runs every tick).
///
/// It reads the saved tick count alone, never a counter of its own, so a
/// loaded game keeps the same rhythm as one that never stopped.
pub fn every_nth_tick(n: u64) -> impl FnMut(Res<TickCount>) -> bool + Clone {
    move |tick: Res<TickCount>| (tick.0 + 1).is_multiple_of(n.max(1))
}

/// The fixed-order schedule every engine runs:
/// objects → downed_input → face → place_site → cancel_site → movement →
/// interact → board → dock → flight → tile_damage → work → power → atmosphere
/// → light → item → projectile → gun → recharge → crew_plan → crew_move → medical → fall.
pub(crate) fn default_schedule() -> Schedule {
    let mut schedule = Schedule::new(Tick);
    // One thread: the chain fixes the order, and no system runs beside another.
    schedule.set_executor_kind(ExecutorKind::SingleThreaded);
    schedule.add_systems(
        (
            // The tiles objects cover, as of the start of the tick.
            crate::game::objects::objects_system,
            // A downed player's input goes nowhere (before any takes it).
            crate::game::medical::downed_input_system,
            face_system,
            place_site_system,
            cancel_site_system,
            movement_system,
            interact_system,
            // Debug boarding (F7) runs right after movement, before work.
            board_system,
            // Dock and Undock, then every docked grid's transform from its root.
            dock_system,
            // Helm controls and flight: moves flown grids, then rebuilds
            // docked transforms again.
            flight_system,
            // What this tick's collisions did to the tiles they hit.
            tile_damage_system,
            work_system,
            power_system,
            // Atmosphere runs after power, on a configurable interval.
            atmosphere_system.run_if(every_nth_tick(ATMOS_TICK_INTERVAL)),
            // Lighting runs after power and atmosphere. It caches the
            // derived light map and recomputes only when its inputs change.
            light_system,
            // Items, then the shots in flight, then guns, which fly a new
            // shot's first tick themselves. (Nested: a system tuple holds at
            // most 20.)
            (
                item_system,
                crate::game::guns::projectile_system,
                crate::game::guns::gun_system,
                crate::game::guns::recharge_system,
            )
                .chain(),
            crew_plan_system,
            crew_move_system,
            // Every body's tick: breathing, exposure, organs, healing.
            crate::game::medical::medical_system,
            // Falling runs last, so whatever ends the tick over a hole drops.
            fall_system,
        )
            .chain()
            .in_set(CoreSystems),
    );
    schedule
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::test_support::*;

    /// The ticks recorded by the test systems, in run order.
    #[derive(Resource, Default)]
    struct Runs(Vec<(&'static str, u64)>);

    fn record(name: &'static str) -> impl FnMut(ResMut<Runs>, Res<TickCount>) {
        move |mut runs: ResMut<Runs>, tick: Res<TickCount>| runs.0.push((name, tick.0))
    }

    /// The ticks in `ticks` a system on `every_nth_tick(n)` runs on, in a
    /// schedule made fresh at the first of them (as a load makes one).
    fn interval_runs(n: u64, ticks: std::ops::Range<u64>) -> Vec<u64> {
        let mut schedule = Schedule::new(Tick);
        schedule.add_systems(record("r").run_if(every_nth_tick(n)));
        let mut world = World::new();
        world.init_resource::<Runs>();
        for tick in ticks {
            world.insert_resource(TickCount(tick));
            schedule.run(&mut world);
        }
        world.resource::<Runs>().0.iter().map(|&(_, t)| t).collect()
    }

    #[test]
    fn chained_systems_run_in_order() {
        let mut schedule = Schedule::new(Tick);
        schedule.set_executor_kind(ExecutorKind::SingleThreaded);
        schedule.add_systems((record("a"), record("b"), record("c")).chain());
        let mut world = World::new();
        world.init_resource::<Runs>();
        world.insert_resource(TickCount(0));
        schedule.run(&mut world);
        let names: Vec<&str> = world.resource::<Runs>().0.iter().map(|r| r.0).collect();
        assert_eq!(names, ["a", "b", "c"]);
    }

    #[test]
    fn a_fixed_interval_runs_every_nth_tick() {
        assert_eq!(interval_runs(3, 0..9), vec![2, 5, 8]);
        assert_eq!(interval_runs(1, 0..3), vec![0, 1, 2]);
        assert_eq!(interval_runs(0, 0..2), vec![0, 1]);
    }

    #[test]
    fn a_fixed_interval_keeps_its_rhythm_after_a_load() {
        // A schedule made at tick 4, as after loading a save from tick 4,
        // runs on the same ticks as one that never stopped.
        let continuous = interval_runs(3, 0..12);
        let reloaded = interval_runs(3, 4..12);
        let after: Vec<u64> = continuous.into_iter().filter(|&t| t >= 4).collect();
        assert_eq!(reloaded, after);
    }

    #[test]
    fn an_added_system_runs_after_the_core_systems() {
        let mut engine = GameEngine::new(TileMap::filled(10, 10, TileKind::Floor));
        engine.ecs.init_resource::<Runs>();
        engine.add_system(record("added"));
        engine.tick();
        engine.tick();
        assert_eq!(
            engine.ecs.resource::<Runs>().0,
            [("added", 0), ("added", 1)]
        );
        assert_eq!(engine.tick_count(), 2);
    }
}
