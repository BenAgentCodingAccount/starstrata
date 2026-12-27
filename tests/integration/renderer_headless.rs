//! Headless renderer smoke test — full graphics pipeline end-to-end.
//!
//! Exercises: GameEngine → RenderSnapshot → TilemapRenderer +
//! SpriteRenderer → FrameBuffer → pixel assertions.
//! Pure CPU: no winit, softbuffer, window, or GPU required.
//! Gated behind `#[cfg(feature = "graphics")]`.

#![cfg(feature = "graphics")]

use starstrata::game::heading::Heading;
use starstrata::game::GameEngine;
use starstrata::render::graphics::camera::Camera;
use starstrata::render::graphics::framebuffer::{Color, FrameBuffer};
use starstrata::render::graphics::sprite_loader::SpriteLoader;
use starstrata::render::graphics::sprite_renderer::SpriteRenderer;
use starstrata::render::graphics::tilemap_renderer::TilemapRenderer;
use starstrata::render::snapshot::{build_snapshot, RenderEntity, SpriteLayers};

/// WALL color used by TilemapRenderer defaults.
// Must match TilemapRenderer::new() defaults (src/render/graphics/tilemap_renderer/).
const WALL_COLOR: Color = Color {
    r: 40,
    g: 40,
    b: 60,
    a: 255,
};
/// FLOOR color used by TilemapRenderer defaults.
const FLOOR_COLOR: Color = Color {
    r: 220,
    g: 215,
    b: 200,
    a: 255,
};

fn make_test_sprite() -> starstrata::render::graphics::sprite_loader::Sprite {
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    // Unique per call: tests run in parallel and must not share a fixture file.
    let path = std::env::temp_dir().join(format!(
        "renderer_headless_test_sprite_{}_{n}.png",
        std::process::id()
    ));
    use image::ImageBuffer;
    let img: ImageBuffer<image::Rgba<u8>, Vec<u8>> =
        ImageBuffer::from_fn(2, 2, |_, _| image::Rgba([255, 0, 0, 255]));
    img.save(&path).expect("test fixture png write");
    let sprite = SpriteLoader::load_sprite(&path).expect("load test sprite");
    let _ = std::fs::remove_file(&path);
    sprite
}

#[test]
fn renderer_headless_full_pipeline_draws_tiles_and_entities() {
    let engine = GameEngine::new_with_test_room();
    let mut snapshot = build_snapshot(&engine);
    // This test checks base tile/sprite colors, so disable lighting.
    snapshot.lighting_enabled = false;

    let mut fb = FrameBuffer::new(80, 60).unwrap();
    let cam = Camera::new(80, 60);

    // Draw tilemap.
    let tilemap = TilemapRenderer::new();
    tilemap
        .draw(&snapshot, &cam, &mut fb)
        .expect("tilemap draw should succeed");

    // Floor at an interior tile (e.g. tile (1,1) center → screen ~(41,31)).
    // Camera::new(80,60): world_to_screen(1.5, 1.5) = (1.5*1+40, 1.5*1+30) = (41.5, 31.5)
    // Tile covers pixels around (41,31) with zoom=1.0 → half=0.5 → rect (41,31)..(42,32)
    assert_eq!(fb.pixel(41, 31), Some(FLOOR_COLOR));

    // Wall at border tile (0,0) center → world (0.5,0.5) → screen (40.5, 30.5)
    // rect covers pixels (40,30)..(41,31)
    assert_eq!(fb.pixel(40, 30), Some(WALL_COLOR));

    // Draw player sprite.
    let mut sprite_renderer = SpriteRenderer::new();
    let sprite = make_test_sprite();
    sprite_renderer.register_sprite(1, sprite);

    let mut snapshot_with_entity = snapshot;
    snapshot_with_entity.entities = vec![RenderEntity {
        spot: Default::default(),
        lying: false,
        sprite: 1,
        glyph: '?',
        position: (5, 5), // player at center of 10x10 room
        layer: 0,
        tint: (255, 255, 255, 255),
        heading: Heading::S,
        footprint: (1, 1),
        layers: SpriteLayers::NONE,
    }]
    .into();
    sprite_renderer
        .draw(&snapshot_with_entity, &cam, &mut fb)
        .expect("sprite draw should succeed");

    // Player sprite is red (255,0,0,255) drawn at world (5,5) → screen (45,35)
    // Sprite is 2x2, drawn at screen (45,35), covering pixels (45,35)..(47,37)
    let pixel = fb.pixel(45, 35).expect("player sprite pixel in bounds");
    assert_eq!(pixel.r, 255);
    assert_eq!(pixel.g, 0);
    assert_eq!(pixel.b, 0);
    assert_eq!(pixel.a, 255);
}

#[test]
fn renderer_headless_culling_skips_out_of_view_entities() {
    let engine = GameEngine::new_with_test_room();
    let snapshot = build_snapshot(&engine);

    let mut fb = FrameBuffer::new(80, 60).unwrap();
    // Camera positioned far away so nothing is in view.
    let mut cam = Camera::new(80, 60);
    cam.set_position(10000.0, 10000.0);

    // Draw tilemap — nothing should be drawn.
    let tilemap = TilemapRenderer::new();
    tilemap
        .draw(&snapshot, &cam, &mut fb)
        .expect("tilemap draw should succeed");
    assert!(fb.as_bytes().iter().all(|&b| b == 0));

    // Draw entities — all culled.
    let mut sprite_renderer = SpriteRenderer::new();
    let sprite = make_test_sprite();
    sprite_renderer.register_sprite(1, sprite);

    let mut snapshot_with_entity = snapshot;
    snapshot_with_entity.entities = vec![RenderEntity {
        spot: Default::default(),
        lying: false,
        sprite: 1,
        glyph: '?',
        position: (5, 5),
        layer: 0,
        tint: (255, 255, 255, 255),
        heading: Heading::S,
        footprint: (1, 1),
        layers: SpriteLayers::NONE,
    }]
    .into();
    sprite_renderer
        .draw(&snapshot_with_entity, &cam, &mut fb)
        .expect("sprite draw should succeed");
    assert!(fb.as_bytes().iter().all(|&b| b == 0));
}

#[test]
fn renderer_headless_deterministic_same_snapshot_same_pixels() {
    let engine_a = GameEngine::new_with_test_room();
    let engine_b = GameEngine::new_with_test_room();
    let snapshot_a = build_snapshot(&engine_a);
    let snapshot_b = build_snapshot(&engine_b);

    let mut fb_a = FrameBuffer::new(80, 60).unwrap();
    let mut fb_b = FrameBuffer::new(80, 60).unwrap();
    let cam = Camera::new(80, 60);

    let tilemap_a = TilemapRenderer::new();
    let tilemap_b = TilemapRenderer::new();
    tilemap_a
        .draw(&snapshot_a, &cam, &mut fb_a)
        .expect("tilemap draw should succeed");
    tilemap_b
        .draw(&snapshot_b, &cam, &mut fb_b)
        .expect("tilemap draw should succeed");

    assert_eq!(fb_a.as_bytes(), fb_b.as_bytes());
}
