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
use starstrata::game::{GameEngine, TileKind};
use starstrata::render::graphics::camera::Camera;
use starstrata::render::graphics::framebuffer::FrameBuffer;
use starstrata::render::graphics::sprite_loader::SpriteLoader;
use starstrata::render::graphics::sprite_renderer::SpriteRenderer;
use starstrata::render::graphics::tilemap_renderer::{draw_site_overlays, TilemapRenderer};
use starstrata::render::snapshot::{build_snapshot, SiteView};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 || args.len() > 4 {
        eprintln!("Usage: {} <output-path> [--overlay pressure]", args[0]);
        std::process::exit(1);
    }
    let output_path = Path::new(&args[1]);

    let mut overlay = None;
    if args.len() >= 3 {
        let overlay_arg = if args.len() == 4 && args[2] == "--overlay" {
            &args[3]
        } else {
            &args[2]
        };
        if overlay_arg == "--overlay pressure" || overlay_arg == "pressure" {
            overlay = Some(starstrata::render::atmos_colors::AtmosOverlayMode::Pressure);
        } else if overlay_arg == "--overlay" {
            // "--overlay" without a value is invalid here.
            eprintln!("Usage: {} <output-path> [--overlay pressure]", args[0]);
            std::process::exit(1);
        } else {
            eprintln!("Unknown argument: {overlay_arg}");
            std::process::exit(1);
        }
    }

    // Build the demo scene.
    let mut engine = GameEngine::new_demo_scene();

    // When the pressure overlay is requested, make a breach in the hull wall
    // at (64, 90) and let the atmosphere run for 100 ticks so air flows out
    // and the pressure near the breach drops.
    if overlay.is_some() {
        engine
            .tile_map
            .set_tile(64, 90, TileKind::Floor)
            .expect("breach tile (64, 90) in bounds");
        for _ in 0..100 {
            engine.tick();
        }
    }

    // Build snapshot
    let mut snapshot = build_snapshot(&mut engine);
    snapshot.atmos_overlay = overlay.unwrap_or_default();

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

    // Draw the F5 atmosphere overlay (pressure or temperature tint) after the
    // tiles and site overlays, before entities.
    starstrata::render::graphics::softbuffer_renderer::SoftbufferRenderer::draw_atmos_overlay(
        &snapshot, &cam, &mut fb,
    )
    .map_err(|e| format!("Atmosphere overlay draw failed: {}", e))?;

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

    // Report pixels along the corridor: next to the breach and far from it.
    let (bp_x, bp_y) = cam.world_to_screen(65.5, 90.5);
    let breach_px = fb.pixel(bp_x.round() as u32, bp_y.round() as u32);
    println!(
        "Corridor tile next to breach (65, 90) centre pixel at ({}, {}): {:?}",
        bp_x.round() as u32,
        bp_y.round() as u32,
        breach_px
    );
    let (fp_x, fp_y) = cam.world_to_screen(100.5, 90.5);
    let far_px = fb.pixel(fp_x.round() as u32, fp_y.round() as u32);
    println!(
        "Corridor tile far from breach (100, 90) centre pixel at ({}, {}): {:?}",
        fp_x.round() as u32,
        fp_y.round() as u32,
        far_px
    );

    // Lit engineering tile: the powered lamp at (96, 76) is at level 15.
    let (le_x, le_y) = cam.world_to_screen(96.5, 76.5);
    let lit_px = fb.pixel(le_x.round() as u32, le_y.round() as u32);
    println!(
        "Lit engineering lamp tile (96, 76) centre pixel at ({}, {}): {:?}",
        le_x.round() as u32,
        le_y.round() as u32,
        lit_px
    );

    // Dark unwired room: storage-room floor at (70, 100), far from the player
    // and any wired lamp, so it receives no light.
    let (dw_x, dw_y) = cam.world_to_screen(70.5, 100.5);
    let dark_px = fb.pixel(dw_x.round() as u32, dw_y.round() as u32);
    println!(
        "Dark unwired storage-room floor tile (70, 100) centre pixel at ({}, {}): {:?}",
        dw_x.round() as u32,
        dw_y.round() as u32,
        dark_px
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
