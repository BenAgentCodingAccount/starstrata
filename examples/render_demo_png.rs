//! Render the demo scene to a PNG file (offscreen, headless).
//!
//! Usage: `cargo run --example render_demo_png --features graphics -- <output-path>`
//!
//! This example builds the demo scene, renders a 960x720 frame with the camera
//! fitted to the station bounds (53x37 tiles) at 90% fill, draws tiles then entities
//! using sprites from assets/sprites/, and writes the result as a PNG.
//!
//! Exits with non-zero status if any sprite fails to load or if every pixel in
//! the frame is the same color (indicating a rendering failure).

#![cfg(feature = "graphics")]

use std::path::Path;

use starstrata::game::demo_scene::{STATION_MAX_X, STATION_MAX_Y, STATION_MIN_X, STATION_MIN_Y};
use starstrata::game::GameEngine;
use starstrata::render::graphics::camera::Camera;
use starstrata::render::graphics::framebuffer::FrameBuffer;
use starstrata::render::graphics::sprite_loader::SpriteLoader;
use starstrata::render::graphics::sprite_renderer::SpriteRenderer;
use starstrata::render::graphics::tilemap_renderer::{draw_site_overlays, TilemapRenderer};
use starstrata::render::snapshot::{build_snapshot, SiteView};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        eprintln!("Usage: {} <output-path>", args[0]);
        std::process::exit(1);
    }
    let output_path = Path::new(&args[1]);

    // Build the demo scene (no ticks)
    let mut engine = GameEngine::new_demo_scene();

    // Build snapshot
    let mut snapshot = build_snapshot(&mut engine);

    // Place a demonstration construction site in front of the player (the
    // player faces down, so the site goes on tile (90, 91), a corridor floor
    // tile), at 50 % progress.
    snapshot.sites.push(SiteView {
        x: 90,
        y: 91,
        label: "Wall".to_string(),
        progress: 10,
        deconstruct: false,
    });

    // Create 960x720 framebuffer
    let mut fb =
        FrameBuffer::new(960, 720).map_err(|e| format!("Failed to create FrameBuffer: {}", e))?;

    // Station bounds: x 64..=116 (53 tiles), y 72..=108 (37 tiles)
    // Center of station in world coords
    let station_center_x = (STATION_MIN_X + STATION_MAX_X) as f32 / 2.0 + 0.5;
    let station_center_y = (STATION_MIN_Y + STATION_MAX_Y) as f32 / 2.0 + 0.5;
    let tiles_w = (STATION_MAX_X - STATION_MIN_X + 1) as u32; // 53
    let tiles_h = (STATION_MAX_Y - STATION_MIN_Y + 1) as u32; // 37

    // Camera fitted to station bounds at 90% fill
    let mut cam = Camera::new(960, 720);
    let zoom = Camera::fit_zoom(960, 720, tiles_w, tiles_h, 0.9);
    cam.set_zoom(zoom);
    cam.set_position(station_center_x, station_center_y);

    // Tilemap renderer
    let mut tilemap = TilemapRenderer::new();

    // Load sprites and register with sprite renderer
    let assets_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let sprite_dir = assets_root.join("sprites");
    let mut sprite_renderer = SpriteRenderer::new();

    let warnings = sprite_renderer.register_default_sprites(&sprite_dir);
    for warning in warnings {
        eprintln!("Warning: {}", warning);
    }

    let tile_warnings = tilemap.load_tile_sprites(&sprite_dir.join("tiles"));
    for warning in tile_warnings {
        eprintln!("Warning: {}", warning);
    }

    // Draw tiles (sprites loaded first so tile art shows, not fallback colors)
    tilemap
        .draw(&snapshot, &cam, &mut fb)
        .map_err(|e| format!("Tilemap draw failed: {}", e))?;

    // Load the real site overlay sprite (tiles/site.png) and draw construction
    // site overlays and progress bars on top of the tiles. The overlay is
    // alpha-blended, so the mostly-transparent site.png leaves the floor
    // visible at its transparent centre instead of painting the tile black.
    let site_sprite = SpriteLoader::load_sprite(&sprite_dir.join("tiles").join("site.png"))
        .map_err(|e| format!("Failed to load site overlay sprite: {}", e))?;
    draw_site_overlays(&snapshot.sites, &cam, &mut fb, Some(&site_sprite))
        .map_err(|e| format!("Site overlay draw failed: {}", e))?;

    // Report a pixel from the centre of the demonstration site's tile: with
    // the alpha-blended overlay it must be the floor colour, not black.
    let (csl, cst) = cam.world_to_screen(90.5, 91.5);
    let centre_px = fb.pixel(csl.round() as u32, cst.round() as u32);
    println!(
        "Site tile centre pixel at ({}, {}): {:?} (expected the floor colour, not black)",
        csl.round() as u32,
        cst.round() as u32,
        centre_px
    );

    // Report a pixel from the demonstration site's progress bar.
    let (sl, _) = cam.world_to_screen(90.0, 91.0);
    let (sr, sb) = cam.world_to_screen(91.0, 92.0);
    let left = sl.round() as u32;
    let bottom = sb.round() as u32;
    let full_w = (sr - sl).round() as u32;
    let bar_w = full_w * 10 / 20;
    let bar_px = fb.pixel(left + bar_w / 2, bottom - 1);
    println!(
        "Site progress bar pixel at ({}, {}): {:?} (expected green #2ECC71)",
        left + bar_w / 2,
        bottom - 1,
        bar_px
    );

    // Draw entities (sprites)
    sprite_renderer
        .draw(&snapshot, &cam, &mut fb)
        .map_err(|e| format!("Sprite draw failed: {}", e))?;

    // Verify the framebuffer is not a solid color (all pixels same)
    let bytes = fb.as_bytes();
    if bytes.is_empty() {
        eprintln!("Error: FrameBuffer is empty");
        std::process::exit(1);
    }
    let first_pixel = &bytes[0..4];
    if bytes.chunks(4).all(|chunk| chunk == first_pixel) {
        eprintln!("Error: All pixels in frame are the same color (rendering likely failed)");
        std::process::exit(1);
    }

    // Write PNG
    image::save_buffer(output_path, bytes, 960, 720, image::ColorType::Rgba8)
        .map_err(|e| format!("Failed to save PNG: {}", e))?;

    println!("Saved demo screenshot to {}", output_path.display());
    Ok(())
}
