//! Benchmark `TilemapRenderer::draw` with and without tile sprites and lighting.
//!
//! Usage: `cargo run --example bench_draw --features graphics --release`
//!
//! Builds the demo snapshot, sets a 1920x1080 camera at zoom 32, and times
//! 20 calls of `TilemapRenderer::draw` in several configurations:
//! colour tiles (no sprites), colour tiles with the pressure overlay, tile
//! sprites with lighting off, and tile sprites with lighting on (using the
//! demo's real `LightMap`). Also reports the time to build the darkened
//! sprite cache.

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

    // With the pressure atmosphere overlay drawn on top of the colour tiles.
    let mut snapshot = snapshot;
    snapshot.atmos_overlay = starstrata::render::atmos_colors::AtmosOverlayMode::Pressure;
    let mut total = 0.0;
    for _ in 0..ITERATIONS {
        let start = Instant::now();
        renderer.draw(&snapshot, &cam, &mut fb).unwrap();
        starstrata::render::graphics::softbuffer_renderer::SoftbufferRenderer::draw_atmos_overlay(
            &snapshot, &cam, &mut fb,
        )
        .unwrap();
        total += start.elapsed().as_secs_f64();
    }
    let overlay_ms = total / ITERATIONS as f64 * 1000.0;
    println!(
        "Colour tiles + pressure overlay: {:.3} ms/frame (avg over {ITERATIONS})",
        overlay_ms
    );
    if overlay_ms < 2.0 * color_ms {
        println!("TARGET MET: pressure overlay under 2x colour-tile time");
    } else {
        println!("TARGET NOT MET: pressure overlay >= 2x colour-tile time");
    }

    // Time how long the darkened sprite cache takes to build.
    let cache_start = Instant::now();
    let tile_warnings = renderer.load_tile_sprites(&assets_root.join("sprites/tiles"));
    for w in &tile_warnings {
        eprintln!("Warning: {w}");
    }
    let cache_ms = cache_start.elapsed().as_secs_f64() * 1000.0;
    println!("Darkened sprite cache build time: {:.3} ms", cache_ms);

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
    if sprite_on_ms < 2.0 * color_ms {
        println!("TARGET MET: lit sprites under 2x colour-tile time");
    } else {
        println!("TARGET NOT MET: lit sprites >= 2x colour-tile time");
    }
    if sprite_on_ms < 2.0 * color_ms {
        println!("TARGET MET: lit sprites under 2x colour-tile time");
    } else {
        println!("TARGET NOT MET: lit sprites >= 2x colour-tile time");
    }
}
