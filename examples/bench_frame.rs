//! Benchmark one window frame's CPU work, step by step: a tick, the
//! snapshot, what the possessed person sees, and the frame's quads.
//! Usage: `cargo run --example bench_frame --features graphics [--release]`
//!
//! Run it both ways: the dev build is what `cargo run` plays. The GPU's own
//! time is not in it. Each scene also prints a check number made from the
//! frames' contents, so a speedup can be seen to draw the same picture.

use std::path::Path;
use std::time::Instant;

use starstrata::game::GameEngine;
use starstrata::render::graphics::camera::Camera;
use starstrata::render::graphics::frame::RenderAssets;
use starstrata::render::graphics::gpu::batch::build_frame;
use starstrata::render::sight::look_around;
use starstrata::render::snapshot::build_snapshot_blended;

const WARMUP_TICKS: u32 = 30;
const TICKS: u32 = 20;
/// Frames drawn a tick: 60 a second at 10 ticks a second.
const FRAMES: u32 = 6;

fn bench(label: &str, mut engine: GameEngine, zoom: f32, assets: &mut RenderAssets) {
    for _ in 0..WARMUP_TICKS {
        engine.tick();
    }
    let mut camera = Camera::new(1920, 1080);
    let at = engine.player_position().map_or((100.0, 75.0), |p| {
        (f32::from(p.x) + 0.5, f32::from(p.y) + 0.5)
    });
    camera.set_position(at.0, at.1);
    camera.set_zoom(zoom);
    let mut times = [0.0f64; 4];
    let mut check = 0u64;
    let mut quads = 0;
    for _ in 0..TICKS {
        let t = Instant::now();
        engine.tick();
        times[0] += t.elapsed().as_secs_f64();
        for f in 0..FRAMES {
            let t = Instant::now();
            let mut snapshot = build_snapshot_blended(&engine, f * 65536 / FRAMES);
            times[1] += t.elapsed().as_secs_f64();
            let t = Instant::now();
            snapshot.grids.sight = look_around(&engine, &snapshot);
            times[2] += t.elapsed().as_secs_f64();
            let t = Instant::now();
            let batch = build_frame(assets, &snapshot, &camera, &|_| true).expect("a frame");
            times[3] += t.elapsed().as_secs_f64();
            quads = batch.quads.len();
            check = check
                .wrapping_mul(31)
                .wrapping_add(fnv(format!("{:?}", batch.quads).as_bytes()));
        }
    }
    let frames = f64::from(TICKS * FRAMES);
    let tick = times[0] / f64::from(TICKS) * 1000.0;
    let [snap, sight, build] = [times[1], times[2], times[3]].map(|t| t / frames * 1000.0);
    println!(
        "{label}: frame {:.3} ms (snapshot {snap:.3}, sight {sight:.3}, quads {build:.3}; {quads} quads), tick {tick:.3} ms, check {check:016x}",
        snap + sight + build
    );
}

/// FNV-1a.
fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let mut assets = RenderAssets::new();
    assets.load_from(&root, starstrata::game::Defs::builtin());
    let demo = GameEngine::new_demo_scene;
    bench("possessed", demo(), 32.0, &mut assets);
    let mut free = demo();
    free.release_player();
    bench("free camera", free, 32.0, &mut assets);
    let mut far = demo();
    far.release_player();
    bench("free camera, zoomed out", far, 12.0, &mut assets);
}
