//! TilemapRenderer public API integration tests.
//!
//! Moved from `src/render/graphics/tilemap_renderer.rs` inline `#[cfg(test)]`
//! module. Uses only the public `TilemapRenderer`, `FrameBuffer`, `Camera`,
//! and `RenderSnapshot` API.

use starstrata::game::world::TileKind;
use starstrata::render::graphics::camera::Camera;
use starstrata::render::graphics::framebuffer::{Color, FrameBuffer};
use starstrata::render::graphics::tilemap_renderer::TilemapRenderer;
use starstrata::render::snapshot::RenderSnapshot;

fn make_snapshot(w: u32, h: u32) -> RenderSnapshot {
    RenderSnapshot {
        tiles: vec![TileKind::Floor; (w * h) as usize],
        width: w,
        height: h,
        player_position: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![],
        ui: Vec::new(),
        tile_states: vec![],
        inventory: vec![],
    }
}

#[test]
fn tilemap_renderer_new_default_colors_draw_floor() {
    let r = TilemapRenderer::new();
    let mut fb = FrameBuffer::new(10, 10).unwrap();
    let cam = Camera::new(10, 10);
    let snap = make_snapshot(1, 1);
    let _ = r.draw(&snap, &cam, &mut fb);
    assert_eq!(
        fb.pixel(5, 5),
        Some(Color {
            r: 220,
            g: 215,
            b: 200,
            a: 255,
        })
    );
}

#[test]
fn tilemap_renderer_set_colors_changes_wall_and_floor() {
    let mut r = TilemapRenderer::new();
    r.set_colors(
        Color {
            r: 10,
            g: 20,
            b: 30,
            a: 255,
        },
        Color {
            r: 40,
            g: 50,
            b: 60,
            a: 255,
        },
    );
    let mut fb = FrameBuffer::new(10, 10).unwrap();
    let cam = Camera::new(10, 10);
    let mut snap = make_snapshot(1, 1);
    snap.tiles[0] = TileKind::Wall;
    let _ = r.draw(&snap, &cam, &mut fb);
    assert_eq!(
        fb.pixel(5, 5),
        Some(Color {
            r: 10,
            g: 20,
            b: 30,
            a: 255,
        })
    );
}

#[test]
fn tilemap_renderer_draw_fills_visible_tiles() {
    let r = TilemapRenderer::new();
    let mut fb = FrameBuffer::new(4, 4).unwrap();
    let cam = Camera::new(4, 4);
    // view rect: (-2,-2) to (2,2). Tile (0,0) center world (0.5,0.5)
    // -> screen (2.5, 2.5), rect covers pixels (2,2)..(3,3).
    let mut snap = make_snapshot(3, 3);
    snap.tiles[0] = TileKind::Wall; // (0,0)
    snap.tiles[1] = TileKind::Wall; // (1,0)
    let _ = r.draw(&snap, &cam, &mut fb);
    assert_eq!(
        fb.pixel(2, 2),
        Some(Color {
            r: 40,
            g: 40,
            b: 60,
            a: 255,
        })
    );
}

#[test]
fn tilemap_renderer_view_rect_culling_skips_out_of_view_tiles() {
    let r = TilemapRenderer::new();
    let mut fb = FrameBuffer::new(4, 4).unwrap();
    // Camera positioned far away so no tiles are in view.
    let mut cam = Camera::new(4, 4);
    cam.set_position(1000.0, 1000.0);
    let mut snap = make_snapshot(3, 3);
    snap.tiles.fill(TileKind::Wall);
    let res = r.draw(&snap, &cam, &mut fb);
    assert!(res.is_ok());
    // Framebuffer should remain transparent black (nothing drawn).
    assert!(fb.as_bytes().iter().all(|&b| b == 0));
}
