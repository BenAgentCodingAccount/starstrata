//! Benchmark `TilemapRenderer::draw` with and without tile sprites and lighting.
//!
//! Usage: `cargo run --example bench_draw --features graphics --release`
//!
//! Builds the demo snapshot, sets a 1920x1080 camera at zoom 32, and times
//! 20 calls of `TilemapRenderer::draw` in several configurations:
//! colour tiles (no sprites), colour tiles with the pressure overlay, tile
//! sprites with lighting off, tile sprites with lighting on (using the
//! demo's real `LightMap`), and lit tile sprites with the pressure overlay.
//! Also reports the time to load sprites and build the darkened and tinted
//! caches.

fn main() {
    #[cfg(feature = "graphics")]
    run_bench();
    #[cfg(not(feature = "graphics"))]
    {
        println!("bench_draw requires --features graphics; run with:");
        println!("  cargo run --example bench_draw --features graphics --release");
    }
}

#[cfg(feature = "graphics")]
fn run_bench() {
    use std::path::Path;
    use std::time::Instant;

    use starstrata::game::demo_scene::{
        STATION_MAX_X, STATION_MAX_Y, STATION_MIN_X, STATION_MIN_Y,
    };
    use starstrata::game::GameEngine;
    use starstrata::render::graphics::camera::Camera;
    use starstrata::render::graphics::framebuffer::FrameBuffer;
    use starstrata::render::graphics::tilemap_renderer::TilemapRenderer;
    use starstrata::render::snapshot::build_snapshot;

    const ITERATIONS: u32 = 20;

    // Build the demo scene (no ticks).
    let mut engine = GameEngine::new_demo_scene();
    let snapshot = build_snapshot(&mut engine);

    // 1920x1080 framebuffer, camera at zoom 32 centered on the station.
    let mut fb = FrameBuffer::new(1920, 1080).expect("framebuffer");
    let mut cam = Camera::new(1920, 1080);
    let station_center_x = (STATION_MIN_X + STATION_MAX_X) as f32 / 2.0 + 0.5;
    let station_center_y = (STATION_MIN_Y + STATION_MAX_Y) as f32 / 2.0 + 0.5;
    cam.set_position(station_center_x, station_center_y);
    cam.set_zoom(32.0);

    let assets_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");

    // Baseline: colour tiles (no sprites loaded).
    let mut renderer = TilemapRenderer::new();
    let mut total = 0.0;
    for _ in 0..ITERATIONS {
        let start = Instant::now();
        renderer.draw(&snapshot, &cam, &mut fb).unwrap();
        total += start.elapsed().as_secs_f64();
    }
    let color_ms = total / ITERATIONS as f64 * 1000.0;
    println!(
        "Colour tiles (no sprites): {:.3} ms/frame (avg over {ITERATIONS})",
        color_ms
    );

    // Colour tiles with the pressure overlay on: tinted tiles get a blended
    // fill colour, once per tile.
    let mut snapshot = snapshot;
    let pressure = starstrata::render::atmos_colors::AtmosOverlayMode::Pressure;
    snapshot.atmos_overlay = pressure;
    let overlay_ms = time_draw(&renderer, &snapshot, &cam, &mut fb, ITERATIONS);
    println!(
        "Colour tiles + pressure overlay: {:.3} ms/frame (avg over {ITERATIONS})",
        overlay_ms
    );
    report_target("colour + pressure overlay", overlay_ms, color_ms);
    snapshot.atmos_overlay = starstrata::render::atmos_colors::AtmosOverlayMode::Off;

    // Time how long the darkened sprite cache takes to build.
    let cache_start = Instant::now();
    let tile_warnings = renderer.load_tile_sprites(
        &assets_root.join("sprites/tiles"),
        starstrata::game::Defs::builtin(),
    );
    for w in &tile_warnings {
        eprintln!("Warning: {w}");
    }
    let cache_ms = cache_start.elapsed().as_secs_f64() * 1000.0;
    println!(
        "Sprite load + darkened and tinted cache build time: {:.3} ms",
        cache_ms
    );

    // Tile sprites with lighting off (every tile draws at level 15).
    let mut snapshot_off = snapshot.clone();
    snapshot_off.lighting_enabled = false;
    let mut total = 0.0;
    for _ in 0..ITERATIONS {
        let start = Instant::now();
        renderer.draw(&snapshot_off, &cam, &mut fb).unwrap();
        total += start.elapsed().as_secs_f64();
    }
    let sprite_off_ms = total / ITERATIONS as f64 * 1000.0;
    println!(
        "Tile sprites, lighting off: {:.3} ms/frame (avg over {ITERATIONS})",
        sprite_off_ms
    );

    // Tile sprites with lighting on, using the demo's real LightMap.
    let mut snapshot_on = snapshot;
    snapshot_on.lighting_enabled = true;
    let mut total = 0.0;
    for _ in 0..ITERATIONS {
        let start = Instant::now();
        renderer.draw(&snapshot_on, &cam, &mut fb).unwrap();
        total += start.elapsed().as_secs_f64();
    }
    let sprite_on_ms = total / ITERATIONS as f64 * 1000.0;
    println!(
        "Tile sprites, lighting on: {:.3} ms/frame (avg over {ITERATIONS})",
        sprite_on_ms
    );
    println!(
        "Ratio (lit sprites / colour): {:.2}",
        sprite_on_ms / color_ms
    );
    report_target("lit sprites", sprite_on_ms, color_ms);

    // Tile sprites, lighting on, with the pressure overlay on: tinted tiles
    // draw from their pre-tinted copies.
    let mut snapshot_overlay = snapshot_on;
    snapshot_overlay.atmos_overlay = pressure;
    let lit_overlay_ms = time_draw(&renderer, &snapshot_overlay, &cam, &mut fb, ITERATIONS);
    println!(
        "Tile sprites, lighting on + pressure overlay: {:.3} ms/frame (avg over {ITERATIONS})",
        lit_overlay_ms
    );
    report_target("lit sprites + pressure overlay", lit_overlay_ms, color_ms);
}

/// Average milliseconds per `TilemapRenderer::draw` over `iterations` calls.
#[cfg(feature = "graphics")]
fn time_draw(
    renderer: &starstrata::render::graphics::tilemap_renderer::TilemapRenderer,
    snapshot: &starstrata::render::snapshot::RenderSnapshot,
    cam: &starstrata::render::graphics::camera::Camera,
    fb: &mut starstrata::render::graphics::framebuffer::FrameBuffer,
    iterations: u32,
) -> f64 {
    let mut total = 0.0;
    for _ in 0..iterations {
        let start = std::time::Instant::now();
        renderer.draw(snapshot, cam, fb).unwrap();
        total += start.elapsed().as_secs_f64();
    }
    total / iterations as f64 * 1000.0
}

/// Print whether `ms` is under twice the colour-tile time.
#[cfg(feature = "graphics")]
fn report_target(label: &str, ms: f64, color_ms: f64) {
    if ms < 2.0 * color_ms {
        println!("TARGET MET: {label} under 2x colour-tile time");
    } else {
        println!("TARGET NOT MET: {label} >= 2x colour-tile time");
    }
}
