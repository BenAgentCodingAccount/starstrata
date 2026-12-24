//! Benchmark the atmosphere step on the demo map.
//!
//! Usage: `cargo run --example bench_atmos --release`
//!
//! Builds the demo scene, breaches the hull wall at (62, 89) so air keeps
//! moving, and averages 200
//! `atmosphere_step` calls. Prints milliseconds per step.

use std::time::Instant;

use starstrata::game::atmosphere::atmosphere_step;
use starstrata::game::world::TileKind;
use starstrata::game::GameEngine;

fn main() {
    run_bench();
}

fn run_bench() {
    const STEPS: u32 = 200;

    let mut engine = GameEngine::new_demo_scene();
    // Breach at (62, 89) so air keeps moving.
    engine
        .tile_map_mut()
        .set_tile(62, 89, TileKind::Floor)
        .expect("breach tile (62, 89) in bounds");

    let station = engine.base_level_mut();

    let mut total = 0.0;
    for _ in 0..STEPS {
        let start = Instant::now();
        atmosphere_step(&mut station.atmos, &station.tile_map);
        total += start.elapsed().as_secs_f64();
    }

    let ms_per_step = total / STEPS as f64 * 1000.0;
    println!(
        "atmosphere_step: {:.3} ms/step (avg over {STEPS})",
        ms_per_step
    );
}
