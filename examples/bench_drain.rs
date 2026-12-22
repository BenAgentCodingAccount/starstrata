//! How fast a hull breach drains a room, and what the atmosphere costs
//! while it does.
//!
//! Usage: `cargo run --example bench_drain --release`
//!
//! A sealed 7×7 room with one hull tile opened to space, and a
//! second room behind an open door beside it: the ticks until the air in
//! each is down to a half and a tenth. Then the demo station with its
//! corridor breached: the atmosphere system's milliseconds a tick.

use std::time::Instant;

use starstrata::game::grid::GridId;
use starstrata::game::systems::atmosphere_system;
use starstrata::game::world::{TileKind, TileMap, TileState};
use starstrata::game::GameEngine;

/// A hull wall at the west end of the demo station's corridor.
const HULL: (u16, u16) = (36, 89);

/// Air on level 0 of the primary grid inside `x` by `y`.
fn air(
    engine: &GameEngine,
    x: std::ops::RangeInclusive<u16>,
    y: std::ops::RangeInclusive<u16>,
) -> u64 {
    let level = engine
        .grids()
        .get(GridId::PRIMARY)
        .and_then(|g| g.level(0))
        .expect("level 0");
    y.flat_map(|y| x.clone().map(move |x| (x, y)))
        .map(|(x, y)| level.atmos.mix(x, y).total())
        .sum()
}

/// Tick until the air in the box is `1 / part` of `start`.
fn ticks_to(engine: &mut GameEngine, area: [u16; 4], start: u64, part: u64) -> u32 {
    let [x0, x1, y0, y1] = area;
    let mut ticks = 0;
    while air(engine, x0..=x1, y0..=y1) > start / part && ticks < 20_000 {
        engine.tick();
        ticks += 1;
    }
    ticks
}

fn report(name: &str, engine: &mut GameEngine, area: [u16; 4]) {
    let [x0, x1, y0, y1] = area;
    let start = air(engine, x0..=x1, y0..=y1);
    let half = ticks_to(engine, area, start, 2);
    let tenth = half + ticks_to(engine, area, start, 10);
    println!("{name}: half after {half} ticks, a tenth after {tenth}");
}

/// Two 7×7 rooms side by side, joined by an open door; the left one's hull
/// is open to space at one tile.
fn rooms() -> GameEngine {
    let mut map = TileMap::filled(19, 11, TileKind::Space);
    for y in 1..=9 {
        for x in 1..=17 {
            let wall = y == 1 || y == 9 || x == 1 || x == 9 || x == 17;
            let kind = if wall {
                TileKind::Wall
            } else {
                TileKind::Floor
            };
            map.set_tile(x, y, kind).expect("in bounds");
        }
    }
    map.set_tile(9, 5, TileKind::Door).expect("in bounds");
    map.set_state(9, 5, TileState::Door { open: true })
        .expect("a door");
    let mut engine = GameEngine::new(map);
    let level = engine.base_level_mut();
    level.atmos = starstrata::game::atmosphere::Atmosphere::new_filled(&level.tile_map);
    level
        .tile_map
        .set_tile(1, 5, TileKind::Floor)
        .expect("in bounds");
    engine
}

fn demo() -> GameEngine {
    let mut engine = GameEngine::new_demo_scene();
    let map = engine.tile_map_mut();
    map.set_tile(HULL.0, HULL.1, TileKind::Floor)
        .expect("in bounds");
    engine
}

fn main() {
    report("Breached room", &mut rooms(), [2, 8, 2, 8]);
    report("Room behind it", &mut rooms(), [10, 16, 2, 8]);
    // The atmosphere system alone, on the breached demo.
    let mut engine = demo();
    const TICKS: u32 = 300;
    let mut schedule = bevy_ecs::schedule::Schedule::default();
    schedule.add_systems(atmosphere_system);
    schedule.run(&mut engine.ecs);
    let start = Instant::now();
    for _ in 0..TICKS {
        schedule.run(&mut engine.ecs);
    }
    let ms = start.elapsed().as_secs_f64() * 1000.0 / f64::from(TICKS);
    println!("Atmosphere system, breached demo: {ms:.3} ms a tick");
}
