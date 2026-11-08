//! SpriteRenderer public API integration tests.
//!
//! Moved from `src/render/graphics/sprite_renderer.rs` inline `#[cfg(test)]`
//! module. Uses only the public `SpriteRenderer`, `SpriteLoader`, `Camera`,
//! `FrameBuffer`, and `RenderEntity` API.
//!
//! NOTE: `new_is_empty` accesses the private `sprites` field and remains
//! inline in `src/render/graphics/sprite_renderer.rs`.

use starstrata::render::graphics::camera::Camera;
use starstrata::render::graphics::framebuffer::FrameBuffer;
use starstrata::render::graphics::sprite_loader::SpriteLoader;
use starstrata::render::graphics::sprite_renderer::SpriteRenderer;
use starstrata::render::snapshot::{RenderEntity, RenderSnapshot};

fn make_test_sprite() -> starstrata::render::graphics::sprite_loader::Sprite {
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    // Unique per call: tests run in parallel and must not share a fixture file.
    let path = std::env::temp_dir().join(format!(
        "sprite_renderer_test_sprite_{}_{n}.png",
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
fn sprite_renderer_register_sprite_inserts_and_rejects_duplicate() {
    let mut renderer = SpriteRenderer::new();
    let sprite = make_test_sprite();

    // `register_sprite` returns true on insert, false on duplicate (public API)
    assert!(renderer.register_sprite(1, sprite.clone()));
    assert!(!renderer.register_sprite(1, sprite));
}

#[test]
fn sprite_renderer_draw_renders_registered_sprite() {
    let mut renderer = SpriteRenderer::new();
    let sprite = make_test_sprite();
    renderer.register_sprite(1, sprite);

    let mut fb = FrameBuffer::new(8, 8).unwrap();
    let mut camera = Camera::new(8, 8);
    camera.set_position(0.0, 0.0);

    let snapshot = RenderSnapshot {
        tiles: vec![],
        width: 0,
        height: 0,
        player_position: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![RenderEntity {
            sprite: 1,
            position: (0, 0),
            layer: 0,
            tint: (255, 255, 255, 255),
        }],
    };

    assert!(renderer.draw(&snapshot, &camera, &mut fb).is_ok());
    let pixel = fb.pixel(4, 4).expect("center pixel in bounds");
    assert_eq!(pixel.r, 255);
    assert_eq!(pixel.g, 0);
    assert_eq!(pixel.b, 0);
    assert_eq!(pixel.a, 255);
}

#[test]
fn sprite_renderer_draw_skips_unregistered_sprite() {
    let renderer = SpriteRenderer::new();
    let mut fb = FrameBuffer::new(8, 8).unwrap();
    let camera = Camera::new(8, 8);

    let snapshot = RenderSnapshot {
        tiles: vec![],
        width: 0,
        height: 0,
        player_position: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![RenderEntity {
            sprite: 999,
            position: (0, 0),
            layer: 0,
            tint: (255, 255, 255, 255),
        }],
    };

    assert!(renderer.draw(&snapshot, &camera, &mut fb).is_ok());
    // Buffer should remain transparent black.
    assert!(fb.as_bytes().iter().all(|&b| b == 0));
}
