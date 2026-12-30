//! The tick schedule: a `bevy_ecs` [`Schedule`] of every tick system in a
//! fixed order (`default_schedule`), and the resources systems share within
//! a tick (the grids, the tick count; its commands are in
//! [`crate::game::orders`]).
//!
//! Every system is chained after the one before it and the schedule runs on
//! one thread, so the order is exactly the registration order. That order is
//! part of determinism: changing it changes results (AGENTS.md Rule #4).

use bevy_ecs::prelude::*;
use bevy_ecs::schedule::{ExecutorKind, ScheduleLabel, SystemConfigs};

use crate::game::atmosphere::ATMOS_TICK_INTERVAL;
use crate::game::grid::Grids;
use crate::game::lighting::light_system;
use crate::game::systems::{
    atmosphere_system, board_system, cancel_site_system, crew_move_system, crew_plan_system,
    dock_system, face_system, fall_system, flight_system, interact_system, item_system,
    movement_system, place_site_system, power_system, tile_damage_system, work_system,
};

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

/// Run `body` with the grids taken out of `world` for its length: the usual
/// shape of a tick system, which needs both.
pub fn with_grids<R>(world: &mut World, body: impl FnOnce(&mut World, &mut Grids) -> R) -> R {
    world.resource_scope(|world, mut grids: Mut<Grids>| body(world, &mut grids))
}

/// A run condition: true on the n-th tick, the 2n-th and so on, whenever
/// `tick + 1` is a multiple of `n` (`n` of 0 runs every tick).
///
/// It reads the saved tick count alone, never a counter of its own, so a
/// loaded game keeps the same rhythm as one that never stopped.
pub fn every_nth_tick(n: u64) -> impl FnMut(Res<TickCount>) -> bool + Clone {
    move |tick: Res<TickCount>| (tick.0 + 1).is_multiple_of(n.max(1))
}

/// Every tick system, in the one order they run in. The schedule is made of
/// this list, and so is what the tick benchmark times
/// (`examples/bench_tick.rs`), so a system added here is in both.
pub fn core_systems() -> Vec<SystemConfigs> {
    fn one<M>(system: impl IntoSystemConfigs<M>) -> SystemConfigs {
        system.into_configs()
    }
    vec![
        // The tiles objects cover, as of the start of the tick.
        one(crate::game::objects::objects_system),
        // A downed person's commands go nowhere (before any takes them).
        one(crate::game::medical::downed_input_system),
        one(face_system),
        one(place_site_system),
        one(cancel_site_system),
        one(movement_system),
        // Using what is ahead, then loading fuel, ore or materials into it.
        one(interact_system),
        one(crate::game::power::fuel::refuel_system),
        one(crate::game::refining::tend_system),
        one(crate::game::fabricator::tend_system),
        one(crate::game::stocking::stock_system),
        one(crate::game::crafting::parts::fit_system),
        one(crate::game::sensors::tend_system),
        one(crate::game::farming::tend_system),
        // Debug boarding (F7) runs right after movement, before work.
        one(board_system),
        // Dock and Undock, then every docked grid's transform from its root.
        one(dock_system),
        // Helm controls and flight: moves flown grids, then rebuilds
        // docked transforms again. Then raiders' ships that got there
        // dock, and ships whose drive is engaged change sector.
        one(flight_system),
        one(crate::game::raid::raid_system),
        one(crate::game::trade::trade_system),
        one(crate::game::sector::transit_system),
        // Those adrift, past every grid where it ends the tick.
        one(crate::game::spacewalk::drift::drift_system),
        one(crate::game::remains::flung::flung_system),
        // New sites turn up on the system map.
        one(crate::game::sector::turn_up_system),
        // Whoever waited at a beacon and is found joins.
        one(crate::game::survivors::join_system),
        // What this tick's collisions did to the tiles they hit.
        one(tile_damage_system),
        // Then a ship frame built this tick becomes a ship.
        one(work_system),
        one(crate::game::shipyard::shipyard_system),
        // What signal wires switch, then power, then mining modules,
        // refineries, fabricators, sensors, life support, pumps and crops on
        // the tiles that got it, then what goes wrong with a reactor under
        // load.
        one(crate::game::signals::signals_system),
        one(power_system),
        one(crate::game::machine_log::machine_log_system
            .run_if(every_nth_tick(crate::game::machine_log::EVERY))),
        one(crate::game::mining::mining_system),
        one(crate::game::refining::refining_system),
        one(crate::game::fabricator::fabricator_system),
        one(crate::game::sensors::sensor_system),
        one(crate::game::atmosphere::life_support::life_support_system),
        one(crate::game::pipes::pipes_system),
        one(crate::game::farming::farming_system),
        one(crate::game::power::fault::fault_system),
        // Atmosphere runs after power, on a configurable interval; then
        // loose items catch fire and burn in the air it left
        // (`crate::game::fire`).
        one(atmosphere_system.run_if(every_nth_tick(ATMOS_TICK_INTERVAL))),
        one(crate::game::fire::extinguish::spray_system),
        one(crate::game::fire::fire_system),
        // Lighting runs after power and atmosphere. It caches the
        // derived light map and recomputes only when its inputs change.
        one(light_system),
        // Items, then the shots in flight, then turrets (on this tick's
        // power) and guns, which fly a new shot's first tick themselves.
        one(item_system),
        // Things off the fallen, by the same rules.
        one(crate::game::looting::loot_system),
        // Then what is put in and out of morgue drawers, incinerators and
        // ejection chutes.
        one(crate::game::remains::holder::holder_system),
        one(crate::game::guns::projectile_system),
        one(crate::game::turrets::turret_system),
        one(crate::game::guns::gun_system),
        one(crate::game::guns::recharge_system),
        one(crate::game::medical::fill_tanks_system),
        // Blows struck, then breaching charges stuck on and going off.
        one(crate::game::melee::melee_system),
        one(crate::game::breach::breach_system),
        one(crate::game::meteoroids::meteoroid_system),
        // The combat AI decides before crew plan, so those it engages
        // get no job or routine this tick; what it fires goes off next
        // tick (`crate::game::ai`).
        one(crate::game::ai::combat_system),
        one(crate::game::spacing::spacing_system),
        one(crew_plan_system),
        one(crew_move_system),
        // Every body's tick: breathing, exposure, organs, healing.
        one(crate::game::medical::medical_system),
        // Then who tires, who rests and who has fun, and how they feel, in this tick's
        // light and air.
        one(crate::game::sleep::sleep_system),
        one(crate::game::fun::fun_system),
        one(crate::game::mood::mood_system),
        // Floors left hanging come down once every tile has changed.
        // Falling runs last of what moves anything, so whatever ends the tick
        // over a hole drops.
        // Then what was put down this tick gets its spot on its tile, and
        // the activity log writes down what the tick brought.
        one(crate::game::collapse::collapse_system),
        one(fall_system),
        // Rocks with nothing left of them are gone.
        one(crate::game::sector::spent_system),
        one(crate::game::spots::spot_system),
        one(crate::game::activity::activity_system),
    ]
}

/// The schedule every engine runs: [`core_systems`], each after the one
/// before it.
pub(crate) fn default_schedule() -> Schedule {
    let mut schedule = Schedule::new(Tick);
    // One thread: the chain fixes the order, and no system runs beside another.
    schedule.set_executor_kind(ExecutorKind::SingleThreaded);
    let chained = core_systems()
        .into_iter()
        .reduce(|before, next| (before, next).chain());
    schedule.add_systems(chained.expect("there are systems").in_set(CoreSystems));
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

    /// As the tick benchmark runs them, to time each.
    #[test]
    fn the_systems_run_one_by_one_as_the_schedule_does() {
        let mut whole = GameEngine::new_demo_scene();
        let mut apart = GameEngine::new_demo_scene();
        let mut each: Vec<Schedule> = core_systems()
            .into_iter()
            .map(|system| {
                let mut schedule = Schedule::new(Tick);
                schedule.set_executor_kind(ExecutorKind::SingleThreaded);
                schedule.add_systems(system);
                schedule
            })
            .collect();
        for _ in 0..30 {
            whole.tick();
            apart.tick_with(|_, world| each.iter_mut().for_each(|s| s.run(world)));
        }
        assert_eq!(whole.canonical_hash(), apart.canonical_hash());
    }
}
