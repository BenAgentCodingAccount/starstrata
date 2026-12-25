//! Benchmark whole ticks, system by system, to find where tick time goes.
//! Usage: `cargo run --example bench_tick --release`
//!
//! Three scenes: the demo as it starts; a crowded demo with extra crew and
//! items spread over the station's floor; and the demo with the shuttle
//! undocked and flown in circles beside the station, so collision runs. Each system runs in its own
//! one-system schedule, in `default_schedule()`'s order, so its `Local`
//! state persists and its time can be measured alone. Before timing, the
//! benchmark checks that this order gives the same hash as `GameEngine::tick`,
//! so it fails loudly if the real schedule changes and this list does not.

use std::time::Instant;

use bevy_ecs::prelude::*;
use bevy_ecs::schedule::{ExecutorKind, ScheduleLabel};
use starstrata::game::atmosphere::ATMOS_TICK_INTERVAL;
use starstrata::game::defs::Who;
use starstrata::game::engine::PossessedActor;
use starstrata::game::equipment::outfit::dress;
use starstrata::game::lighting::light_system;
use starstrata::game::objects::objects_system;
use starstrata::game::routine::{CrewRole as RoutineCrewRole, Phase};
use starstrata::game::systems::*;
use starstrata::game::world::{
    CrewRole, Heading, MoveSpeed, OpenedDoor, Path, Piloting, Position, Routine, StepCooldown,
    TileKind,
};
use starstrata::game::{skills, spawn_with_id, Crew, GameEngine, TickCount};

const WARMUP_TICKS: u64 = 50;
const TICKS: u64 = 1000;
const EXTRA_CREW: usize = 200;
const EXTRA_ITEMS: usize = 2000;

#[derive(ScheduleLabel, Debug, Clone, PartialEq, Eq, Hash)]
struct One;

/// One system alone in a schedule.
fn alone<M>(system: impl IntoSystemConfigs<M>) -> Schedule {
    let mut schedule = Schedule::new(One);
    schedule.set_executor_kind(ExecutorKind::SingleThreaded);
    schedule.add_systems(system);
    schedule
}

/// Every default system in `default_schedule()`'s order, each alone.
fn systems() -> Vec<(&'static str, Schedule)> {
    vec![
        ("objects", alone(objects_system)),
        (
            "downed_input",
            alone(starstrata::game::medical::downed_input_system),
        ),
        ("face", alone(face_system)),
        ("place_site", alone(place_site_system)),
        ("cancel_site", alone(cancel_site_system)),
        ("movement", alone(movement_system)),
        ("interact", alone(interact_system)),
        (
            "refuel",
            alone(starstrata::game::power::fuel::refuel_system),
        ),
        ("tend", alone(starstrata::game::refining::tend_system)),
        ("tend_fab", alone(starstrata::game::fabricator::tend_system)),
        ("tend_sensor", alone(starstrata::game::sensors::tend_system)),
        ("board", alone(board_system)),
        ("dock", alone(dock_system)),
        ("flight", alone(flight_system)),
        ("transit", alone(starstrata::game::sector::transit_system)),
        ("tile_damage", alone(tile_damage_system)),
        ("work", alone(work_system)),
        ("signals", alone(starstrata::game::signals::signals_system)),
        ("power", alone(power_system)),
        ("mining", alone(starstrata::game::mining::mining_system)),
        (
            "refining",
            alone(starstrata::game::refining::refining_system),
        ),
        (
            "fabricator",
            alone(starstrata::game::fabricator::fabricator_system),
        ),
        ("sensor", alone(starstrata::game::sensors::sensor_system)),
        (
            "life_support",
            alone(starstrata::game::atmosphere::life_support::life_support_system),
        ),
        ("pipes", alone(starstrata::game::pipes::pipes_system)),
        ("fault", alone(starstrata::game::power::fault::fault_system)),
        ("atmosphere", alone(atmosphere_system)),
        ("fire", alone(starstrata::game::fire::fire_system)),
        ("light", alone(light_system)),
        ("item", alone(item_system)),
        (
            "projectile",
            alone(starstrata::game::guns::projectile_system),
        ),
        ("turret", alone(starstrata::game::turrets::turret_system)),
        ("gun", alone(starstrata::game::guns::gun_system)),
        ("recharge", alone(starstrata::game::guns::recharge_system)),
        ("combat", alone(starstrata::game::ai::combat_system)),
        ("spacing", alone(starstrata::game::spacing::spacing_system)),
        ("crew_plan", alone(crew_plan_system)),
        ("crew_move", alone(crew_move_system)),
        ("medical", alone(starstrata::game::medical::medical_system)),
        (
            "collapse",
            alone(starstrata::game::collapse::collapse_system),
        ),
        ("fall", alone(fall_system)),
        (
            "activity",
            alone(starstrata::game::activity::activity_system),
        ),
    ]
}

/// One tick as `GameEngine::tick` runs it, timing each system into `times`.
fn timed_tick(
    engine: &mut GameEngine,
    systems: &mut [(&'static str, Schedule)],
    times: &mut [f64],
) {
    engine.tick_with(|_, world| {
        let tick = world.resource::<TickCount>().0;
        for (i, (name, schedule)) in systems.iter_mut().enumerate() {
            if *name == "atmosphere" && !(tick + 1).is_multiple_of(ATMOS_TICK_INTERVAL.max(1)) {
                continue;
            }
            let start = Instant::now();
            schedule.run(world);
            times[i] += start.elapsed().as_secs_f64();
        }
    });
}

/// The demo with extra crew on the station's floor tiles and extra items
/// spread over the rest, placed in a fixed order.
fn crowded_demo() -> GameEngine {
    crowd(false)
}

/// The same crowd, dressed, with bodies and skills like the demo's own crew,
/// so they take jobs, carry things and work.
fn working_demo() -> GameEngine {
    crowd(true)
}

fn crowd(able: bool) -> GameEngine {
    let mut engine = GameEngine::new_demo_scene();
    let map = &engine.base_level().tile_map;
    let mut floor = Vec::new();
    for y in 0..map.height() {
        for x in 0..map.width() {
            if map.tile(x, y) == Some(TileKind::Floor) && !map.is_blocked(x, y) {
                floor.push((x, y));
            }
        }
    }
    let crew_step = (floor.len() / EXTRA_CREW).max(1);
    for (n, &(x, y)) in floor.iter().step_by(crew_step).take(EXTRA_CREW).enumerate() {
        // The demo's four routines: 0 and 1 are engineers', 2 and 3
        // quartermasters'.
        let def_index = (n % 4) as u8;
        let role = if def_index < 2 {
            RoutineCrewRole::Engineer
        } else {
            RoutineCrewRole::Quartermaster
        };
        let who = spawn_with_id(
            &mut engine.ecs,
            (
                Position::primary(x, y),
                Crew,
                CrewRole(role),
                Path(vec![]),
                MoveSpeed { ticks_per_step: 3 },
                StepCooldown(0),
                OpenedDoor(Vec::new()),
                Heading::S,
                Routine {
                    def_index,
                    phase: if n % 3 == 0 { Phase::Work } else { Phase::Home },
                    phase_ticks_left: 50 + (n * 37 % 300) as u32,
                    idle_ticks_left: 0,
                    replan_ticks_left: 0,
                },
            ),
        );
        if able {
            dress(&mut engine.ecs, who, Who::Crew, Some(role));
            skills::give(&mut engine.ecs, who, Who::Crew, Some(role));
        }
    }
    if able {
        starstrata::game::medical::give_bodies(&mut engine.ecs);
    }
    let item_step = (floor.len() / EXTRA_ITEMS).max(1);
    for (n, &(x, y)) in floor
        .iter()
        .skip(1)
        .step_by(item_step)
        .take(EXTRA_ITEMS)
        .enumerate()
    {
        let item = engine.defs().new_item(1 + (n % 6) as u16, 1);
        spawn_with_id(&mut engine.ecs, (Position::primary(x, y), item));
    }
    engine
}

/// The demo with the shuttle undocked and the player at its helm, thrusting
/// forward while turning, so it circles beside the station.
fn flying_demo() -> GameEngine {
    let mut engine = GameEngine::new_demo_scene();
    let station = engine.grids_mut().iter().next().map(|g| g.id);
    let shuttle = engine
        .grids_mut()
        .iter()
        .map(|g| g.id)
        .find(|&id| Some(id) != station)
        .expect("the demo has a shuttle");
    starstrata::game::dock::undock(engine.grids_mut(), shuttle, |_| false)
        .expect("the shuttle starts docked");
    let map = &engine
        .grids_mut()
        .get(shuttle)
        .expect("shuttle")
        .levels
        .iter()
        .next()
        .expect("a level")
        .1
        .tile_map;
    let mut helm = None;
    for y in 0..map.height() {
        for x in 0..map.width() {
            if map.tile(x, y) == Some(TileKind::Helm) {
                helm = Some((x, y));
            }
        }
    }
    let (hx, hy) = helm.expect("the shuttle has a helm");
    let player = engine
        .ecs
        .resource::<PossessedActor>()
        .0
        .expect("the demo has a player");
    let mut piloting = Piloting::new(shuttle, 0, (hx, hy));
    piloting.forward = 1;
    piloting.turn = 1;
    engine.ecs.entity_mut(player).insert((
        Position {
            grid: shuttle,
            x: hx,
            y: hy + 1,
            z: 0,
        },
        piloting,
    ));
    engine
}

/// Check the manual order against `GameEngine::tick`, then time `TICKS`
/// ticks after a warm-up and print each system's share. The hash the scene
/// ends at is printed too: a speedup that changes nothing keeps it.
fn bench(label: &str, make: fn() -> GameEngine) {
    let mut reference = make();
    let mut manual = make();
    let mut systems = systems();
    let mut times = vec![0.0; systems.len()];
    for _ in 0..WARMUP_TICKS {
        reference.tick();
        timed_tick(&mut manual, &mut systems, &mut times);
    }
    assert_eq!(
        reference.canonical_hash(),
        manual.canonical_hash(),
        "bench_tick's system list no longer matches default_schedule()"
    );

    times.iter_mut().for_each(|t| *t = 0.0);
    let start = Instant::now();
    for _ in 0..TICKS {
        timed_tick(&mut manual, &mut systems, &mut times);
    }
    let total = start.elapsed().as_secs_f64();

    println!(
        "{label}: {:.3} ms/tick (avg over {TICKS} ticks), ends at {:016x}",
        total / TICKS as f64 * 1000.0,
        manual.canonical_hash()
    );
    let mut rows: Vec<(&str, f64)> = systems.iter().map(|(n, _)| *n).zip(times).collect();
    rows.sort_by(|a, b| b.1.total_cmp(&a.1));
    for (name, t) in rows {
        println!(
            "  {name:<12} {:>8.4} ms/tick  {:>5.1}%",
            t / TICKS as f64 * 1000.0,
            t / total * 100.0
        );
    }
}

fn main() {
    bench("demo", GameEngine::new_demo_scene);
    bench(
        &format!("crowded demo (+{EXTRA_CREW} crew, +{EXTRA_ITEMS} items)"),
        crowded_demo,
    );
    bench(
        &format!("working crowd (+{EXTRA_CREW} able crew, +{EXTRA_ITEMS} items)"),
        working_demo,
    );
    // The flying scene must really fly, or it measures nothing.
    let mut check = flying_demo();
    let poses = |e: &mut GameEngine| -> Vec<_> {
        e.grids_mut()
            .iter()
            .map(|g| (g.transform.x, g.transform.y, g.transform.angle))
            .collect()
    };
    let before = poses(&mut check);
    for _ in 0..WARMUP_TICKS {
        check.tick();
    }
    assert_ne!(before, poses(&mut check), "the shuttle did not move");
    bench("flying shuttle (thrust and turn)", flying_demo);
}
