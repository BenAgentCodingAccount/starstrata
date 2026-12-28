//! Benchmark the full light-map recompute on the demo map.
//! Usage: `cargo run --example bench_light --release`

use std::time::Instant;

use bevy_ecs::system::{IntoSystem, System};

use starstrata::game::lighting::compute_light_map;
use starstrata::game::world::{Decoration, Position};
use starstrata::game::GameEngine;

fn main() {
    const ITERS: u32 = 500;

    let mut engine = GameEngine::new_demo_scene();
    engine.tick();

    let decorations: Vec<(Position, u16)> = engine
        .ecs
        .query::<(&Position, &Decoration)>()
        .iter(&engine.ecs)
        .map(|(p, d)| (*p, d.kind))
        .collect();
    let player_pos = engine.player_position();
    let station = engine.base_level();

    let mut total = 0.0;
    for _ in 0..ITERS {
        let start = Instant::now();
        let _ = compute_light_map(
            engine.defs(),
            &station.tile_map,
            &station.power,
            &decorations,
            player_pos,
        );
        total += start.elapsed().as_secs_f64();
    }

    let ms_per_recompute = total / ITERS as f64 * 1000.0;
    println!(
        "compute_light_map: {:.3} ms/recompute (avg over {ITERS}) on demo map",
        ms_per_recompute
    );
    moving_lamp(ITERS);
}

/// The whole light system, with someone's helmet lamp moving a tile every
/// tick.
fn moving_lamp(ticks: u32) {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    let who = engine.player().expect("someone possessed");
    let home = *engine.ecs.get::<Position>(who).expect("on a grid");
    let mut light = IntoSystem::into_system(starstrata::game::lighting::light_system);
    light.initialize(&mut engine.ecs);
    light.run((), &mut engine.ecs);
    let start = Instant::now();
    for i in 0..ticks {
        let x = home.x + (i % 2) as u16;
        engine.ecs.entity_mut(who).insert(home.with_xy(x, home.y));
        light.run((), &mut engine.ecs);
    }
    let ms = start.elapsed().as_secs_f64() / f64::from(ticks) * 1000.0;
    println!("light system, a carried light moving: {ms:.3} ms/tick");
}
