//! Benchmark the full light-map recompute on the demo map.
//! Usage: `cargo run --example bench_light --release`

use std::time::Instant;

use starstrata::game::lighting::compute_light_map;
use starstrata::game::world::{Decoration, Position};
use starstrata::game::GameEngine;

fn main() {
    const ITERS: u32 = 500;

    let mut engine = GameEngine::new_demo_scene();
    engine.tick();

    let station = engine.grids.primary();
    let decorations: Vec<(Position, u16)> = engine
        .ecs
        .query::<(&Position, &Decoration)>()
        .iter(&engine.ecs)
        .map(|(p, d)| (*p, d.kind))
        .collect();
    let player_pos = engine.player_position();

    let mut total = 0.0;
    for _ in 0..ITERS {
        let start = Instant::now();
        let _ = compute_light_map(
            &station.level(0).unwrap().tile_map,
            &station.level(0).unwrap().power,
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
}
