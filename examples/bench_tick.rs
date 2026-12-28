//! Benchmark whole ticks, system by system, to find where tick time goes.
//! Usage: `cargo run --example bench_tick --release [-- <ticks>]`
//!
//! The scenes: the demo as it starts; a crowded demo with extra crew and
//! items spread over the station's floor, and one where they work; the demo's
//! own crew at a building site, part of it walled in; and the demo with the shuttle
//! undocked and flown in circles beside the station, so collision runs.
//! Each of `core_systems()`, which the real schedule is made of, runs in a
//! schedule of its own, so its `Local` state persists and its time can be
//! measured alone. Before timing, the benchmark checks that this gives the
//! same hash as `GameEngine::tick`.
//!
//! `-- <ticks>` times that many ticks a scene (CI runs a few, so that the
//! benchmark never stops working unseen).

use std::time::Instant;

use bevy_ecs::prelude::*;
use bevy_ecs::schedule::{ExecutorKind, ScheduleLabel};
use starstrata::game::defs::Who;
use starstrata::game::engine::PossessedActor;
use starstrata::game::equipment::outfit::dress;
use starstrata::game::routine::{CrewRole as RoutineCrewRole, Phase};
use starstrata::game::schedule::core_systems;
use starstrata::game::world::{
    CrewRole, Heading, MoveSpeed, OpenedDoor, Path, Piloting, Position, Routine, StepCooldown,
    TileKind,
};
use starstrata::game::{skills, spawn_with_id, Crew, GameEngine};

const WARMUP_TICKS: u64 = 50;
const TICKS: u64 = 1000;
const EXTRA_CREW: usize = 200;
const EXTRA_ITEMS: usize = 2000;

#[derive(ScheduleLabel, Debug, Clone, PartialEq, Eq, Hash)]
struct One;

/// Every tick system in order, each alone in a schedule.
fn systems() -> Vec<Schedule> {
    let alone = |system| {
        let mut schedule = Schedule::new(One);
        schedule.set_executor_kind(ExecutorKind::SingleThreaded);
        schedule.add_systems(system);
        schedule
    };
    core_systems().into_iter().map(alone).collect()
}

/// The name of the system in `schedule`, which has run: its module and
/// function, less what they all have in common.
fn name(schedule: &Schedule) -> String {
    let (_, system) = schedule
        .systems()
        .expect("it has run")
        .next()
        .expect("a system");
    let name = system.name();
    let short = name.trim_start_matches("starstrata::game::");
    short.trim_end_matches("_system").to_string()
}

/// One tick as `GameEngine::tick` runs it, timing each system into `times`.
fn timed_tick(engine: &mut GameEngine, systems: &mut [Schedule], times: &mut [f64]) {
    engine.tick_with(|_, world| {
        for (schedule, time) in systems.iter_mut().zip(times) {
            let start = Instant::now();
            schedule.run(world);
            *time += start.elapsed().as_secs_f64();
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

/// How many walls are planned at the building site, and how many more are to
/// be taken down in cells with no way in.
const PLANNED: usize = 60;
const WALLED_IN: usize = 12;
const MANY_PLANNED: usize = 600;

/// The demo with its crew free to work, and a lot to build: blueprints over
/// its floor that lack steel there is little of, and sites nobody can get to.
fn building_demo() -> GameEngine {
    planned_demo(PLANNED)
}

/// The same with far more planned than there is steel or hands for.
fn big_plan_demo() -> GameEngine {
    planned_demo(MANY_PLANNED)
}

fn planned_demo(planned: usize) -> GameEngine {
    use starstrata::game::construction::{ConstructionSite, SiteAction, Structure};
    let mut engine = GameEngine::new_demo_scene();
    engine.release_player();
    let map = &mut engine.base_level_mut().tile_map;
    let (w, h) = (map.width(), map.height());
    let open = |map: &starstrata::game::world::TileMap, x: u16, y: u16| {
        (x - 1..=x + 1).all(|x| (y - 1..=y + 1).all(|y| map.tile(x, y) == Some(TileKind::Floor)))
    };
    let tiles = (1..h - 1).flat_map(|y| (1..w - 1).map(move |x| (x, y)));
    let mut cells = Vec::new();
    for (x, y) in tiles.clone().filter(|(x, y)| x % 5 == 0 && y % 4 == 0) {
        if cells.len() < WALLED_IN && open(map, x, y) {
            for (x, y) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                map.set_tile(x, y, TileKind::Wall).expect("on the map");
            }
            cells.push((x, y));
        }
    }
    let floor = |&(x, y): &(u16, u16)| map.tile(x, y) == Some(TileKind::Floor);
    let plans: Vec<_> = tiles
        .filter(floor)
        .step_by(if planned > PLANNED { 5 } else { 23 })
        .take(planned)
        .collect();
    let action = SiteAction::Build(Structure::Wall);
    let grids = std::mem::take(engine.grids_mut());
    for (x, y) in plans {
        let at = Position::primary(x, y);
        starstrata::game::blueprint::place_blueprint(&mut engine.ecs, &grids, at, action, false);
    }
    *engine.grids_mut() = grids;
    for (x, y) in cells {
        let site = ConstructionSite {
            action,
            progress: 0,
        };
        spawn_with_id(&mut engine.ecs, (Position::primary(x, y), site));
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

/// Check the systems one by one against `GameEngine::tick`, then time `ticks`
/// ticks after a warm-up and print each system's share. The hash the scene
/// ends at is printed too: a speedup that changes nothing keeps it.
fn bench(ticks: u64, label: &str, make: fn() -> GameEngine) {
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
        "the systems one by one differ from GameEngine::tick"
    );

    times.iter_mut().for_each(|t| *t = 0.0);
    let start = Instant::now();
    for _ in 0..ticks {
        timed_tick(&mut manual, &mut systems, &mut times);
    }
    let total = start.elapsed().as_secs_f64();

    println!(
        "{label}: {:.3} ms/tick (avg over {ticks} ticks), ends at {:016x}",
        total / ticks as f64 * 1000.0,
        manual.canonical_hash()
    );
    let mut rows: Vec<(String, f64)> = systems.iter().map(name).zip(times).collect();
    rows.sort_by(|a, b| b.1.total_cmp(&a.1));
    for (name, t) in rows {
        println!(
            "  {name:<40} {:>8.4} ms/tick  {:>5.1}%",
            t / ticks as f64 * 1000.0,
            t / total * 100.0
        );
    }
}

fn main() {
    let ticks = std::env::args().nth(1).map_or(TICKS, |n| {
        n.parse().ok().filter(|&n| n > 0).expect("how many ticks")
    });
    bench(ticks, "demo", GameEngine::new_demo_scene);
    bench(
        ticks,
        &format!("crowded demo (+{EXTRA_CREW} crew, +{EXTRA_ITEMS} items)"),
        crowded_demo,
    );
    bench(
        ticks,
        &format!("working crowd (+{EXTRA_CREW} able crew, +{EXTRA_ITEMS} items)"),
        working_demo,
    );
    bench(
        ticks,
        &format!("building site ({PLANNED} blueprints, {WALLED_IN} sites walled in)"),
        building_demo,
    );
    bench(
        ticks,
        &format!("big plan ({MANY_PLANNED} blueprints)"),
        big_plan_demo,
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
    bench(ticks, "flying shuttle (thrust and turn)", flying_demo);
}
