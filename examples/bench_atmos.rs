//! Benchmark the atmosphere step on the demo map.
//!
//! Usage: `cargo run --example bench_atmos --release`
//!
//! Builds the demo scene, breaches the hull wall at (64, 90) so air keeps
//! moving, disables the early-exit optimization, and averages 200
//! `atmosphere_step` calls. Prints milliseconds per step.

use std::ops::DerefMut;
use std::time::Instant;

use starstrata::game::atmosphere::{atmosphere_step, Atmosphere};
use starstrata::game::world::TileKind;
use starstrata::game::GameEngine;

fn main() {
    run_bench();
}

fn run_bench() {
    const STEPS: u32 = 200;

    let mut engine = GameEngine::new_demo_scene();
    // Breach at (64, 90) so air keeps moving and the early exit stays relevant.
    engine
        .tile_map
        .set_tile(64, 90, TileKind::Floor)
        .expect("breach tile (64, 90) in bounds");

    {
        let mut atmos = engine
            .ecs
            .get_resource_mut::<Atmosphere>()
            .expect("Atmosphere resource present");
        atmos.disable_early_exit();
    }

    let mut total = 0.0;
    for _ in 0..STEPS {
        let start = Instant::now();
        {
            let mut atmos = engine
                .ecs
                .get_resource_mut::<Atmosphere>()
                .expect("Atmosphere resource present");
            atmosphere_step(atmos.deref_mut(), &engine.tile_map);
        }
        total += start.elapsed().as_secs_f64();
    }

    let ms_per_step = total / STEPS as f64 * 1000.0;
    println!(
        "atmosphere_step: {:.3} ms/step (avg over {STEPS})",
        ms_per_step
    );
}
