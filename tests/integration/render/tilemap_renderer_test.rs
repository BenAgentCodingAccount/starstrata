//! TilemapRenderer public API integration tests.
//!
//! Moved from `src/render/graphics/tilemap_renderer/` inline `#[cfg(test)]`
//! module. Uses only the public `TilemapRenderer`, `FrameBuffer`, `Camera`,
//! and `RenderSnapshot` API.

use starstrata::game::world::TileKind;
use starstrata::render::atmos_colors::AtmosOverlayMode;
use starstrata::render::graphics::camera::Camera;
use starstrata::render::graphics::framebuffer::{Color, FrameBuffer};
use starstrata::render::graphics::tilemap_renderer::{TileStyle, TilemapRenderer};
use starstrata::render::snapshot::{AtmosView, PowerView, RenderSnapshot};

fn make_snapshot(w: u32, h: u32) -> RenderSnapshot {
    RenderSnapshot {
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
        headings: Vec::new().into(),
        tiles: vec![TileKind::Floor; (w * h) as usize].into(),
        width: w,
        height: h,
        player_position: None,
        player_facing: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![].into(),
        ui: Vec::new(),
        tile_states: vec![].into(),
        inventory: vec![],
        ground_items: vec![],
        crew: vec![].into(),
        power: PowerView::default(),
        atmos: AtmosView::default(),
        atmos_overlay: AtmosOverlayMode::default(),
        light: vec![].into(),
        light_hue: Vec::new().into(),
        lighting_enabled: true,
        grids: Default::default(),
        sites: vec![],
        site_menu: vec![],
        faced_site: None,
        player_action: None,
        vision: Default::default(),
        level: 0,
        ladders: Default::default(),
        depth: 0,
        see_depth: Vec::new().into(),
        roofs: Vec::new().into(),
        laid: Default::default(),
        below: Vec::new().into(),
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

/// Seam test: at zoom 7.3, a 4x4 all-Floor map drawn with TileStyle::Solid
/// has no background-colored pixel inside the map's screen area.
#[test]
fn tilemap_renderer_seam_test_zoom_7_3() {
    let mut r = TilemapRenderer::new();
    // Use Solid style for Floor to avoid plating lines
    r.set_style(
        TileKind::Floor,
        TileStyle::Solid(Color {
            r: 220,
            g: 215,
            b: 200,
            a: 255,
        }),
    );

    let mut fb = FrameBuffer::new(200, 200).unwrap();
    let mut cam = Camera::new(200, 200);
    cam.set_zoom(7.3);
    cam.set_position(2.0, 2.0); // Center on 4x4 map (tiles 0..3)

    let snap = make_snapshot(4, 4);
    let _ = r.draw(&snap, &cam, &mut fb);

    // The 4x4 map at zoom 7.3 centered at (2,2) should cover roughly
    // screen x: [2 - 2*7.3, 2 + 2*7.3) * zoom + 100 = [100 - 14.6, 100 + 14.6) ≈ [85, 115)
    // We check that all pixels in the map's screen area are the floor color,
    // i.e., no "background" (transparent black) pixels inside.
    let _floor_color = Color {
        r: 220,
        g: 215,
        b: 200,
        a: 255,
    };
    let mut found_background = false;
    for y in 85..115 {
        for x in 85..115 {
            if let Some(pixel) = fb.pixel(x, y) {
                if pixel.r == 0 && pixel.g == 0 && pixel.b == 0 && pixel.a == 0 {
                    found_background = true;
                    break;
                }
            }
        }
        if found_background {
            break;
        }
    }
    assert!(
        !found_background,
        "Found background pixel inside map area at zoom 7.3"
    );
}

/// Zoom test: tiles are 3 px wide at zoom 3 and 12 px wide at zoom 12 (±1).
#[test]
fn tilemap_renderer_tile_width_at_zoom() {
    let r = TilemapRenderer::new();
    let mut fb = FrameBuffer::new(100, 100).unwrap();
    let mut cam = Camera::new(100, 100);
    cam.set_position(0.5, 0.5); // Center on tile (0,0)

    // Zoom 3: tile should be ~3px wide
    cam.set_zoom(3.0);
    let mut snap = make_snapshot(1, 1);
    let _ = r.draw(&snap, &cam, &mut fb);
    // Tile (0,0) at zoom 3, camera at (0.5,0.5): screen rect = [50-1.5, 50+1.5) = [48.5, 51.5)
    // Pixel columns 48, 49, 50, 51 (4 pixels) but effectively 3px wide
    // Check that there are non-background pixels in the expected range
    let mut count_zoom3: i32 = 0;
    for x in 47..53 {
        if let Some(pixel) = fb.pixel(x, 50) {
            if pixel.r != 0 || pixel.g != 0 || pixel.b != 0 || pixel.a != 0 {
                count_zoom3 += 1;
            }
        }
    }
    assert!(
        (count_zoom3 - 3).abs() <= 1,
        "Zoom 3: expected ~3px wide, got {}",
        count_zoom3
    );

    // Zoom 12: tile should be ~12px wide
    fb = FrameBuffer::new(400, 400).unwrap();
    cam = Camera::new(400, 400);
    cam.set_position(0.5, 0.5);
    cam.set_zoom(12.0);
    snap = make_snapshot(1, 1);
    let _ = r.draw(&snap, &cam, &mut fb);
    // Tile at zoom 12: screen rect = [200-6, 200+6) = [194, 206) -> 12 pixels
    let mut count_zoom12: i32 = 0;
    for x in 190..210 {
        if let Some(pixel) = fb.pixel(x, 200) {
            if pixel.r != 0 || pixel.g != 0 || pixel.b != 0 || pixel.a != 0 {
                count_zoom12 += 1;
            }
        }
    }
    assert!(
        (count_zoom12 - 12).abs() <= 1,
        "Zoom 12: expected ~12px wide, got {}",
        count_zoom12
    );
}

/// fit_zoom test: fit_zoom(960, 720, 53, 37, 0.9) ≈ 16.30 (±0.01)
/// plus one test with a very wide window.
#[test]
fn camera_fit_zoom() {
    // Standard case: 960x720, 53x37 tiles, 0.9 fill
    let zoom = Camera::fit_zoom(960, 720, 53, 37, 0.9);
    assert!(
        (zoom - 16.30).abs() < 0.01,
        "fit_zoom(960, 720, 53, 37, 0.9) = {}, expected ~16.30",
        zoom
    );

    // Very wide window: 1920x720, same tiles, should be limited by height
    let zoom_wide = Camera::fit_zoom(1920, 720, 53, 37, 0.9);
    // Height-limited: 720 / 37 * 0.9 = 17.51
    assert!(
        (zoom_wide - 17.51).abs() < 0.01,
        "fit_zoom(1920, 720, 53, 37, 0.9) = {}, expected ~17.51",
        zoom_wide
    );
}

/// Plating test at zoom 16: Floor tile (0, 0) has the line color at its
/// top-left pixel and the base color at its center; tile (1, 1) has no lines.
/// At zoom 4, every Floor pixel is the base color (lines only drawn when tile >= 6px).
#[test]
fn tilemap_renderer_plating_test() {
    let r = TilemapRenderer::new(); // Uses default Plating for Floor: base #DCD7C8, line #C8C2B2, every 2

    let base = Color {
        r: 220,
        g: 215,
        b: 200,
        a: 255,
    };
    let line = Color {
        r: 200,
        g: 194,
        b: 178,
        a: 255,
    };

    // Zoom 16: tile is 16px wide, lines should be visible (tile >= 6px)
    let mut fb = FrameBuffer::new(200, 200).unwrap();
    let mut cam = Camera::new(200, 200);
    cam.set_zoom(16.0);
    cam.set_position(1.0, 1.0); // Center on tile (1,1) so (0,0) and (1,1) are visible

    let mut snap = make_snapshot(4, 4);
    let _ = r.draw(&snap, &cam, &mut fb);

    // Tile (0,0): top-left at screen (100 - 16, 100 - 16) = (84, 84) to (100, 100)
    // Top-left pixel (84, 84) should be line color (since it's on tile boundary, every=2)
    let tl = fb.pixel(84, 84).expect("pixel at (84,84)");
    assert_eq!(
        tl, line,
        "Tile (0,0) top-left should be line color at zoom 16"
    );

    // Center of tile (0,0) at (92, 92) should be base color
    let center = fb.pixel(92, 92).expect("pixel at (92,92)");
    assert_eq!(
        center, base,
        "Tile (0,0) center should be base color at zoom 16"
    );

    // Tile (1,1): top-left at (100, 100) to (116, 116)
    // Top-left (100, 100) is on boundary (x=100 is multiple of 16? No, 100%16=4)
    // Actually tile (1,1) has world coords (1,1), screen (100,100) center
    // Top-left = (92, 92), bottom-right = (108, 108)
    // Since every=2, lines at tile boundaries where coord % 2 == 0
    // Tile (1,1) has x=1, y=1, so no lines on its edges
    // All pixels in tile (1,1) should be base color
    let inside = fb.pixel(96, 96).expect("pixel at (96,96)");
    assert_eq!(
        inside, base,
        "Tile (1,1) interior should be base color (no lines) at zoom 16"
    );

    // At zoom 4: tile is 4px wide (< 6px), so no lines drawn, everything is base color
    fb = FrameBuffer::new(100, 100).unwrap();
    cam = Camera::new(100, 100);
    cam.set_zoom(4.0);
    cam.set_position(0.5, 0.5);
    snap = make_snapshot(4, 4);
    let _ = r.draw(&snap, &cam, &mut fb);

    // All floor pixels should be base color
    let mut all_base = true;
    for y in 45..55 {
        for x in 45..55 {
            if let Some(pixel) = fb.pixel(x, y) {
                if pixel != base && pixel.r != 0 {
                    all_base = false;
                    break;
                }
            }
        }
        if !all_base {
            break;
        }
    }
    assert!(
        all_base,
        "At zoom 4 (< 6px), all floor pixels should be base color (no lines)"
    );
}
