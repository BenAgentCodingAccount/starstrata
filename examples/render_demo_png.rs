//! Render the demo scene to a PNG file (offscreen, headless).
//!
//! Usage: `cargo run --example render_demo_png --features graphics -- <output-path>`
//!
//! This example builds the demo scene, renders a 960x720 frame with the camera
//! centered on the player at 8 px per tile (zoom 8), draws tiles then entities
//! using sprites from assets/sprites/, and writes the result as a PNG.
//!
//! Exits with non-zero status if any sprite fails to load or if every pixel in
//! the frame is the same color (indicating a rendering failure).

#![cfg(feature = "graphics")]

use std::path::Path;

use starstrata::game::GameEngine;
use starstrata::render::graphics::camera::Camera;
use starstrata::render::graphics::framebuffer::FrameBuffer;
use starstrata::render::graphics::sprite_loader::SpriteLoader;
use starstrata::render::graphics::sprite_renderer::SpriteRenderer;
use starstrata::render::graphics::tilemap_renderer::TilemapRenderer;
use starstrata::render::snapshot::build_snapshot;

/// Sprite IDs matching the registration order in src/main.rs::load_graphics_assets
/// (wall=0, floor=1, player=2, crew=3, item=4).
const WALL_SPRITE: u32 = 0;
const FLOOR_SPRITE: u32 = 1;
const PLAYER_SPRITE: u32 = 2;
const CREW_SPRITE: u32 = 3;
const ITEM_SPRITE: u32 = 4;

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
    let snapshot = build_snapshot(&mut engine);

    // Create 960x720 framebuffer
    let mut fb =
        FrameBuffer::new(960, 720).map_err(|e| format!("Failed to create FrameBuffer: {}", e))?;

    // Camera centered on player at zoom 8 (8 px per tile)
    let player_pos = snapshot
        .player_position
        .expect("Player position must exist in demo scene");
    let mut cam = Camera::new(960, 720);
    cam.set_zoom(8.0);
    cam.set_position(player_pos.0 as f32 + 0.5, player_pos.1 as f32 + 0.5);

    // Tilemap renderer with fixed tile size 8
    let mut tilemap = TilemapRenderer::new();
    tilemap.set_tile_size_px(8);

    // Draw tiles
    tilemap
        .draw(&snapshot, &cam, &mut fb)
        .map_err(|e| format!("Tilemap draw failed: {}", e))?;

    // Load sprites and register with sprite renderer
    let assets_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let mut sprite_renderer = SpriteRenderer::new();

    let sprite_defs = [
        (WALL_SPRITE, assets_root.join("sprites/tiles/wall.png")),
        (FLOOR_SPRITE, assets_root.join("sprites/tiles/floor.png")),
        (
            PLAYER_SPRITE,
            assets_root.join("sprites/entities/player.png"),
        ),
        (CREW_SPRITE, assets_root.join("sprites/entities/crew.png")),
        (ITEM_SPRITE, assets_root.join("sprites/entities/item.png")),
    ];

    let mut any_failed = false;
    for (id, path) in sprite_defs {
        match SpriteLoader::load_sprite(&path) {
            Ok(sprite) => {
                sprite_renderer.register_sprite(id, sprite);
            }
            Err(e) => {
                eprintln!("Error: failed to load sprite {}: {}", path.display(), e);
                any_failed = true;
            }
        }
    }

    if any_failed {
        std::process::exit(1);
    }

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
