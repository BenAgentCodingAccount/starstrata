//! Tilemap renderer tests.

use super::*;
use crate::game::world::SubfloorKind;
use crate::game::GameEngine;
use crate::render::atmos_colors::{AtmosOverlayMode, VACUUM_BAND};
use crate::render::snapshot::LaidView;
use crate::render::snapshot::{build_snapshot, AtmosView, PowerView};
use image::save_buffer;
use std::path::PathBuf;
use tempfile::tempdir;

mod joined;
mod laid;

#[test]
fn turn_mask_moves_each_side_clockwise() {
    // N = 1, E = 2, S = 4, W = 8.
    assert_eq!(turn_mask(1, 1), 2, "north turns east");
    assert_eq!(turn_mask(5, 1), 10, "north-south turns east-west");
    assert_eq!(turn_mask(9, 2), 6, "north-west turns south-east");
    assert_eq!(turn_mask(8, 3), 4, "west turns south");
    assert_eq!(turn_mask(15, 1), 15);
    assert_eq!(turn_mask(3, 4), 3, "a whole turn");
}

#[test]
fn tile_visual_covers_all_nine_visuals() {
    assert_eq!(tile_visual(TileKind::Wall, None), TileVisual::Wall);
    assert_eq!(tile_visual(TileKind::Floor, None), TileVisual::Floor);
    // A door with no state counts as closed.
    assert_eq!(tile_visual(TileKind::Door, None), TileVisual::DoorClosed);
    assert_eq!(
        tile_visual(TileKind::Door, Some(TileState::Door { open: false })),
        TileVisual::DoorClosed
    );
    assert_eq!(
        tile_visual(TileKind::Door, Some(TileState::Door { open: true })),
        TileVisual::DoorOpen
    );
    // An airlock with no state counts as sealed.
    assert_eq!(
        tile_visual(TileKind::Airlock, None),
        TileVisual::AirlockSealed
    );
    assert_eq!(
        tile_visual(TileKind::Airlock, Some(TileState::Airlock { sealed: true })),
        TileVisual::AirlockSealed
    );
    assert_eq!(
        tile_visual(
            TileKind::Airlock,
            Some(TileState::Airlock { sealed: false })
        ),
        TileVisual::AirlockOpen
    );
    assert_eq!(tile_visual(TileKind::Machine, None), TileVisual::Machine);
    assert_eq!(tile_visual(TileKind::Storage, None), TileVisual::Storage);

    // Every visual has a valid index, and every one with a picture a
    // distinct sprite key (Open has none: it shows the level below; a vein is
    // rock with a coat on).
    let mut names = std::collections::HashSet::new();
    for (i, visual) in TileVisual::ALL.iter().enumerate() {
        assert_eq!(visual.index(), i, "index must match position in ALL");
        match visual.sprite_key(Defs::builtin()) {
            Some(key) if *visual == TileVisual::OreVein => assert!(names.contains(&key)),
            Some(key) => assert!(names.insert(key)),
            None => assert_eq!(*visual, TileVisual::Open),
        }
    }
    assert_eq!(names.len(), TileVisual::ALL.len() - 2);
}

#[test]
fn load_tile_sprites_real_assets_no_warnings() {
    let assets_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/sprites");
    let mut renderer = TilemapRenderer::new();
    let warnings = renderer.load_tile_sprites(&assets_root, Defs::builtin());
    assert!(
        warnings.is_empty(),
        "real tile sprites should load without warnings: {warnings:?}"
    );
    // Every original tile visual should have a sprite from the real
    // assets. The three under-floor sprites (ground, space, subfloor) are
    // optional and not part of the art pack yet, so they may be absent.
    for visual in [
        TileVisual::Wall,
        TileVisual::Floor,
        TileVisual::DoorClosed,
        TileVisual::DoorOpen,
        TileVisual::AirlockSealed,
        TileVisual::AirlockOpen,
        TileVisual::Machine,
        TileVisual::MachineOff,
        TileVisual::Storage,
    ] {
        assert!(
            renderer.tile_sprites[visual.index()].is_some(),
            "{visual:?} sprite should be loaded"
        );
    }
}

#[test]
fn load_tile_sprites_missing_dir_nine_warnings_no_panic() {
    let missing = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("does_not_exist_tiles");
    let mut renderer = TilemapRenderer::new();
    let warnings = renderer.load_tile_sprites(&missing, Defs::builtin());
    // The unpowered machine, refinery, fabricator and sensor console and the four roofs are optional and Open names no
    // picture, so a missing directory warns once per other visual.
    assert_eq!(
        warnings.len(),
        TileVisual::ALL.len() - 9,
        "missing directory warns once per required visual"
    );
    // No sprite should be loaded; all tiles fall back to their color style.
    for visual in TileVisual::ALL {
        assert!(
            renderer.tile_sprites[visual.index()].is_none(),
            "{visual:?} sprite should remain empty"
        );
    }
}

fn red_sprite() -> Sprite {
    Sprite::new_test(16, 16, 255, 0, 0, 255)
}

fn blue_sprite() -> Sprite {
    Sprite::new_test(16, 16, 0, 0, 255, 255)
}

fn floor_snapshot() -> RenderSnapshot {
    RenderSnapshot {
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
        headings: Vec::new().into(),
        tiles: vec![TileKind::Floor].into(),
        width: 1,
        height: 1,
        player_position: None,
        player_facing: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![].into(),
        ui: Vec::new(),
        tile_states: vec![None].into(),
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
        below: Vec::new().into(),
        depth: 0,
        see_depth: Vec::new().into(),
        roofs: Vec::new().into(),
        laid: Default::default(),
    }
}

fn door_snapshot(open: bool) -> RenderSnapshot {
    RenderSnapshot {
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
        headings: Vec::new().into(),
        tiles: vec![TileKind::Door].into(),
        width: 1,
        height: 1,
        player_position: None,
        player_facing: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![].into(),
        ui: Vec::new(),
        tile_states: vec![Some(TileState::Door { open })].into(),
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
        below: Vec::new().into(),
        depth: 0,
        see_depth: Vec::new().into(),
        roofs: Vec::new().into(),
        laid: Default::default(),
    }
}

fn camera_zoom_16() -> Camera {
    let mut camera = Camera::new(32, 32);
    camera.set_position(0.0, 0.0);
    camera.set_zoom(16.0);
    camera
}

#[test]
fn floor_sprite_fills_tile_rect_at_zoom_16() {
    let mut renderer = TilemapRenderer::new();
    renderer.tile_sprites[TileVisual::Floor.index()] = Some(HeadingImages::single(red_sprite()));
    let snapshot = floor_snapshot();
    let camera = camera_zoom_16();
    let mut fb = FrameBuffer::new(32, 32).unwrap();
    renderer.draw(&snapshot, &camera, &mut fb).unwrap();
    let red = Color {
        r: 255,
        g: 0,
        b: 0,
        a: 255,
    };
    assert_eq!(fb.pixel(24, 24), Some(red));
    assert_eq!(fb.pixel(17, 17), Some(red));
    assert_eq!(fb.pixel(30, 17), Some(red));
    assert_eq!(fb.pixel(17, 30), Some(red));
    assert_eq!(fb.pixel(30, 30), Some(red));
    assert_ne!(fb.pixel(15, 15), Some(red));
}

/// One-tile snapshot with standard air at 20 °C, dark (light level 0),
/// with the given tile kind and overlay mode.
fn overlay_snapshot(kind: TileKind, mode: AtmosOverlayMode) -> RenderSnapshot {
    RenderSnapshot {
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
        tiles: vec![kind].into(),
        atmos: AtmosView {
            pressure_pa: vec![101_325].into(),
            temperature_ck: vec![29_315].into(),
            ..AtmosView::default()
        },
        atmos_overlay: mode,
        light: vec![0].into(),
        light_hue: Vec::new().into(),
        ..floor_snapshot()
    }
}

fn draw_centre(renderer: &TilemapRenderer, snapshot: &RenderSnapshot) -> Color {
    let mut fb = FrameBuffer::new(32, 32).unwrap();
    renderer.draw(snapshot, &camera_zoom_16(), &mut fb).unwrap();
    fb.pixel(24, 24).expect("tile centre pixel")
}

fn blended(base: (u8, u8, u8), mode: AtmosOverlayMode, band: u8) -> Color {
    let (r, g, b) = blend_over_opaque(base, band_color(mode, band), OVERLAY_ALPHA);
    Color { r, g, b, a: 255 }
}

fn assert_close(actual: Color, expected: Color, what: &str) {
    let close = |a: u8, b: u8| a.abs_diff(b) <= 1;
    assert!(
        close(actual.r, expected.r) && close(actual.g, expected.g) && close(actual.b, expected.b),
        "{what}: {actual:?} not within 1 of {expected:?}"
    );
}

#[test]
fn overlay_pressure_tints_colour_floor_unlit() {
    // A dark (level 0) floor under the pressure overlay is drawn unlit:
    // its fill colour blended once with the blue band colour.
    let renderer = TilemapRenderer::new();
    let snapshot = overlay_snapshot(TileKind::Floor, AtmosOverlayMode::Pressure);
    let expected = blended((220, 215, 200), AtmosOverlayMode::Pressure, 0);
    assert_eq!(draw_centre(&renderer, &snapshot), expected);
}

#[test]
fn overlay_temperature_tints_colour_floor_green() {
    let renderer = TilemapRenderer::new();
    let snapshot = overlay_snapshot(TileKind::Floor, AtmosOverlayMode::Temperature);
    // 20 °C is band 5, the green #5CBF4E.
    let expected = blended((220, 215, 200), AtmosOverlayMode::Temperature, 5);
    assert_eq!(draw_centre(&renderer, &snapshot), expected);
}

#[test]
fn overlay_floor_sprite_draws_tinted_copy() {
    // A floor with a sprite draws its pre-tinted copy for the band.
    let mut renderer = TilemapRenderer::new();
    renderer.tile_sprites[TileVisual::Floor.index()] = Some(HeadingImages::single(red_sprite()));
    renderer
        .tile_tint
        .register(tile_slot(TileVisual::Floor, Heading::S), &red_sprite());
    let snapshot = overlay_snapshot(TileKind::Floor, AtmosOverlayMode::Pressure);
    let expected = blended((255, 0, 0), AtmosOverlayMode::Pressure, 0);
    assert_eq!(draw_centre(&renderer, &snapshot), expected);
}

#[test]
fn overlay_sprite_without_tinted_copy_still_tints() {
    // A sprite set without `load_tile_sprites` has no tinted copy: it
    // falls back to drawing the sprite and tinting it per pixel.
    let mut renderer = TilemapRenderer::new();
    renderer.tile_sprites[TileVisual::Floor.index()] = Some(HeadingImages::single(red_sprite()));
    let snapshot = overlay_snapshot(TileKind::Floor, AtmosOverlayMode::Pressure);
    let expected = blended((255, 0, 0), AtmosOverlayMode::Pressure, 0);
    assert_close(draw_centre(&renderer, &snapshot), expected, "uncached tint");
}

#[test]
fn overlay_leaves_wall_unchanged_and_lit() {
    // Walls hold no air: under the overlay they draw exactly as with the
    // overlay off, darkened by their light level.
    let renderer = TilemapRenderer::new();
    let on = overlay_snapshot(TileKind::Wall, AtmosOverlayMode::Pressure);
    let off = overlay_snapshot(TileKind::Wall, AtmosOverlayMode::Off);
    let wall_off = draw_centre(&renderer, &off);
    assert_eq!(draw_centre(&renderer, &on), wall_off);
    let wall_full = draw_centre(
        &renderer,
        &RenderSnapshot {
            coats: Vec::new().into(),
            shapes: Vec::new().into(),
            paint: Vec::new().into(),
            ghosts: Vec::new(),
            marks: Vec::new(),
            screens: Default::default(),
            shots: Vec::new(),
            light: vec![15].into(),
            light_hue: Vec::new().into(),
            ..off.clone()
        },
    );
    assert_ne!(
        wall_off, wall_full,
        "the wall is still lit (dark at level 0)"
    );
}

#[test]
fn overlay_space_gets_vacuum_band() {
    let renderer = TilemapRenderer::new();
    let mut snapshot = overlay_snapshot(TileKind::Space, AtmosOverlayMode::Pressure);
    snapshot.atmos.pressure_pa[0] = 0;
    let base = match renderer.styles[TileKind::Space as usize] {
        TileStyle::Solid(c) | TileStyle::Plating { base: c, .. } => (c.r, c.g, c.b),
    };
    let expected = blended(base, AtmosOverlayMode::Pressure, VACUUM_BAND);
    assert_eq!(draw_centre(&renderer, &snapshot), expected);
}

#[test]
fn overlay_off_draws_as_without_atmosphere_data() {
    // With the overlay off, atmosphere data changes nothing.
    let mut renderer = TilemapRenderer::new();
    renderer.tile_sprites[TileVisual::Floor.index()] = Some(HeadingImages::single(red_sprite()));
    renderer
        .tile_tint
        .register(tile_slot(TileVisual::Floor, Heading::S), &red_sprite());
    let with_air = overlay_snapshot(TileKind::Floor, AtmosOverlayMode::Off);
    let without = RenderSnapshot {
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
        light: vec![0].into(),
        light_hue: Vec::new().into(),
        ..floor_snapshot()
    };
    assert_eq!(
        draw_centre(&renderer, &with_air),
        draw_centre(&renderer, &without)
    );
}

#[test]
fn overlay_real_floor_sprite_is_tinted_original() {
    // With the real tile art, a tinted floor's centre pixel is the
    // original floor sprite's pixel blended with the band colour.
    let mut renderer = TilemapRenderer::new();
    let tiles_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join("sprites");
    renderer.load_tile_sprites(&tiles_dir, Defs::builtin());
    let original = renderer
        .tile_sprite(TileVisual::Floor)
        .cloned()
        .expect("floor.png loads");
    let mut fb = FrameBuffer::new(32, 32).unwrap();
    let plain = RenderSnapshot {
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
        light: vec![15].into(),
        light_hue: Vec::new().into(),
        ..floor_snapshot()
    };
    renderer.draw(&plain, &camera_zoom_16(), &mut fb).unwrap();
    let base = fb.pixel(24, 24).unwrap();
    let tinted = draw_centre(
        &renderer,
        &overlay_snapshot(TileKind::Floor, AtmosOverlayMode::Pressure),
    );
    let expected = blended((base.r, base.g, base.b), AtmosOverlayMode::Pressure, 0);
    assert_close(tinted, expected, "real floor tinted");
    assert_eq!(original.width(), crate::render::graphics::native::TILE_PX);
}

#[test]
fn floor_tile_level_0_draws_darkened() {
    // A floor tile at level 0 draws darkened (darken(floor base, 0)).
    let snapshot = RenderSnapshot {
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
        light: vec![0].into(),
        light_hue: Vec::new().into(),
        ..floor_snapshot()
    };
    let renderer = TilemapRenderer::new();
    let mut fb = FrameBuffer::new(32, 32).unwrap();
    let camera = camera_zoom_16();
    renderer.draw(&snapshot, &camera, &mut fb).unwrap();
    // Floor base #DCD7C8 = (220,215,200), darkened at level 0.
    let floor_base = Color {
        r: 220,
        g: 215,
        b: 200,
        a: 255,
    };
    let expected = Color {
        r: 12,
        g: 12,
        b: 11,
        a: 255,
    };
    let actual = fb.pixel(16, 16).expect("tile pixel");
    assert_eq!(actual, expected);
    // Darkened tile must be darker than or equal to the base colour.
    assert!(actual.r <= floor_base.r && actual.g <= floor_base.g && actual.b <= floor_base.b);
}
#[test]
fn floor_sprite_fills_tile_rect_at_zoom_8() {
    let mut renderer = TilemapRenderer::new();
    renderer.tile_sprites[TileVisual::Floor.index()] = Some(HeadingImages::single(red_sprite()));
    let snapshot = floor_snapshot();
    let mut camera = Camera::new(32, 32);
    camera.set_position(0.0, 0.0);
    camera.set_zoom(8.0);
    let mut fb = FrameBuffer::new(32, 32).unwrap();
    renderer.draw(&snapshot, &camera, &mut fb).unwrap();
    let red = Color {
        r: 255,
        g: 0,
        b: 0,
        a: 255,
    };
    assert_eq!(fb.pixel(20, 20), Some(red));
    assert_eq!(fb.pixel(17, 17), Some(red));
    assert_eq!(fb.pixel(22, 17), Some(red));
    assert_eq!(fb.pixel(17, 22), Some(red));
    assert_eq!(fb.pixel(22, 22), Some(red));
    assert_ne!(fb.pixel(15, 15), Some(red));
}

#[test]
fn door_sprite_changes_with_state() {
    let mut renderer = TilemapRenderer::new();
    renderer.tile_sprites[TileVisual::DoorClosed.index()] =
        Some(HeadingImages::single(red_sprite()));
    renderer.tile_sprites[TileVisual::DoorOpen.index()] =
        Some(HeadingImages::single(blue_sprite()));
    let camera = camera_zoom_16();
    let mut fb = FrameBuffer::new(32, 32).unwrap();
    renderer
        .draw(&door_snapshot(false), &camera, &mut fb)
        .unwrap();
    assert_eq!(
        fb.pixel(24, 24),
        Some(Color {
            r: 255,
            g: 0,
            b: 0,
            a: 255
        })
    );
    renderer
        .draw(&door_snapshot(true), &camera, &mut fb)
        .unwrap();
    assert_eq!(
        fb.pixel(24, 24),
        Some(Color {
            r: 0,
            g: 0,
            b: 255,
            a: 255
        })
    );
}

#[test]
fn wall_falls_back_to_style_when_no_tile_sprite() {
    let renderer = TilemapRenderer::new();
    // No tile sprites loaded: every visual falls back to its color style.
    let snapshot = RenderSnapshot {
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
        headings: Vec::new().into(),
        tiles: vec![TileKind::Wall].into(),
        width: 1,
        height: 1,
        player_position: None,
        player_facing: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![].into(),
        ui: Vec::new(),
        tile_states: vec![None].into(),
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
        below: Vec::new().into(),
        depth: 0,
        see_depth: Vec::new().into(),
        roofs: Vec::new().into(),
        laid: Default::default(),
    };
    let camera = camera_zoom_16();
    let mut fb = FrameBuffer::new(32, 32).unwrap();
    renderer.draw(&snapshot, &camera, &mut fb).unwrap();
    let wall = Color {
        r: 40,
        g: 40,
        b: 60,
        a: 255,
    };
    assert_eq!(fb.pixel(24, 24), Some(wall));
}

fn four_tile_floor_snapshot() -> RenderSnapshot {
    RenderSnapshot {
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
        headings: Vec::new().into(),
        tiles: vec![TileKind::Floor; 4].into(),
        width: 4,
        height: 1,
        player_position: None,
        player_facing: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![].into(),
        ui: Vec::new(),
        tile_states: vec![None, None, None, None].into(),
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
        below: Vec::new().into(),
        depth: 0,
        see_depth: Vec::new().into(),
        roofs: Vec::new().into(),
        laid: Default::default(),
    }
}

fn camera_at(zoom: f32) -> Camera {
    let mut camera = Camera::new(200, 200);
    camera.set_position(2.0, 0.0);
    camera.set_zoom(zoom);
    camera
}

/// Combined screen rect of the 4 floor tiles, computed from the same
/// rounded-edge logic used by `draw`, so the test checks exactly the
/// region the renderer is supposed to fill.
fn four_tile_screen_rect(camera: &Camera) -> (i32, i32, i32, i32) {
    let mut left = i32::MAX;
    let mut right = i32::MIN;
    let mut top = i32::MAX;
    let mut bottom = i32::MIN;
    for tx in 0..4 {
        let (sl, st) = camera.world_to_screen(tx as f32, 0.0);
        let (sr, sb) = camera.world_to_screen((tx + 1) as f32, 1.0);
        left = left.min(sl.round() as i32);
        right = right.max(sr.round() as i32);
        top = top.min(st.round() as i32);
        bottom = bottom.max(sb.round() as i32);
    }
    (left, right, top, bottom)
}

/// Every pixel inside the 4 tiles' combined screen rect must be the sprite
/// color, at fractional zooms where tile rects are not a whole number of
/// pixels wide. This catches one-pixel gaps between tiles.
#[test]
fn tile_sprites_leave_no_gaps_at_fractional_zoom() {
    let mut renderer = TilemapRenderer::new();
    renderer.tile_sprites[TileVisual::Floor.index()] = Some(HeadingImages::single(
        Sprite::new_test(16, 16, 255, 0, 0, 255),
    ));
    let snapshot = four_tile_floor_snapshot();
    let red = Color {
        r: 255,
        g: 0,
        b: 0,
        a: 255,
    };

    for zoom in [16.3, 13.7] {
        let camera = camera_at(zoom);
        let mut fb = FrameBuffer::new(200, 200).unwrap();
        renderer.draw(&snapshot, &camera, &mut fb).unwrap();

        let (left, right, top, bottom) = four_tile_screen_rect(&camera);

        // Every pixel inside the combined rect is red — no gaps.
        for y in top..bottom {
            for x in left..right {
                assert_eq!(
                    fb.pixel(x as u32, y as u32),
                    Some(red),
                    "pixel ({x},{y}) at zoom {zoom} should be red, no gaps"
                );
            }
        }
        // Just outside the left edge of the combined rect is the
        // transparent-black background, confirming the rect bounds.
        if left > 0 {
            let mid_y = top + (bottom - top) / 2;
            assert_eq!(
                fb.pixel((left - 1) as u32, mid_y as u32),
                Some(Color {
                    r: 0,
                    g: 0,
                    b: 0,
                    a: 0
                }),
                "pixel just left of the map at zoom {zoom} should be background"
            );
        }
    }
}

#[test]
fn tile_sprite_partly_offscreen_samples_correct_columns() {
    // Sprite: left half red (cols 0-7), right half blue (cols 8-15).
    let sprite = Sprite::new_test_fn(16, 16, |col, _row| {
        if col < 8 {
            [255, 0, 0, 255] // red
        } else {
            [0, 0, 255, 255] // blue
        }
    });

    let mut renderer = TilemapRenderer::new();
    renderer.tile_sprites[TileVisual::Floor.index()] = Some(HeadingImages::single(sprite));
    let snapshot = four_tile_floor_snapshot();

    // Camera so the tile's left 8 screen pixels are cut off by the FB's
    // left edge: screen_left of tile (0,0) = -8 at zoom 16.
    // screen_left = (0 - cam_x) * 16 + 16 = -8  =>  cam_x = 1.5
    let mut camera = Camera::new(32, 32);
    camera.set_position(1.5, 0.0);
    camera.set_zoom(16.0);

    let mut fb = FrameBuffer::new(32, 32).unwrap();
    renderer.draw(&snapshot, &camera, &mut fb).unwrap();

    // The tile's screen rect is [-8, 8) x [16, 32); clipped to the FB it
    // covers columns 0..7. Column 0 is the first on-screen pixel, which
    // samples sprite column 8 (the first blue column), not column 0 (red).
    let blue = Color {
        r: 0,
        g: 0,
        b: 255,
        a: 255,
    };
    for y in 16..32 {
        assert_eq!(fb.pixel(0, y), Some(blue), "row {y} column 0 must be blue");
        assert_eq!(fb.pixel(7, y), Some(blue), "row {y} column 7 must be blue");
    }
}

/// A single-tile snapshot whose only tile is a `Machine` at (0, 0).
fn machine_snapshot(unpowered: bool) -> RenderSnapshot {
    RenderSnapshot {
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
        headings: Vec::new().into(),
        tiles: vec![TileKind::Machine].into(),
        width: 1,
        height: 1,
        player_position: None,
        player_facing: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![].into(),
        ui: Vec::new(),
        tile_states: vec![None].into(),
        inventory: vec![],
        ground_items: vec![],
        crew: vec![].into(),
        power: if unpowered {
            PowerView {
                unpowered_machines: vec![(0, 0)],
                ..PowerView::default()
            }
        } else {
            PowerView::default()
        },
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
        below: Vec::new().into(),
        depth: 0,
        see_depth: Vec::new().into(),
        roofs: Vec::new().into(),
        laid: Default::default(),
    }
}

#[test]
fn unpowered_machine_draws_machine_off_sprite_when_loaded() {
    // machine.png = (100, 150, 200), machine_off.png = blue.
    let mut renderer = TilemapRenderer::new();
    renderer.tile_sprites[TileVisual::Machine.index()] = Some(HeadingImages::single(
        Sprite::new_test(16, 16, 100, 150, 200, 255),
    ));
    renderer.tile_sprites[TileVisual::MachineOff.index()] = Some(HeadingImages::single(
        Sprite::new_test(16, 16, 0, 0, 255, 255),
    ));
    let snapshot = machine_snapshot(true);
    let camera = camera_zoom_16();
    let mut fb = FrameBuffer::new(32, 32).unwrap();
    renderer.draw(&snapshot, &camera, &mut fb).unwrap();
    let blue = Color {
        r: 0,
        g: 0,
        b: 255,
        a: 255,
    };
    assert_eq!(fb.pixel(24, 24), Some(blue));
}

#[test]
fn unpowered_machine_darkened_without_machine_off_sprite() {
    let mut renderer = TilemapRenderer::new();
    renderer.tile_sprites[TileVisual::Machine.index()] = Some(HeadingImages::single(
        Sprite::new_test(16, 16, 100, 150, 200, 255),
    ));
    // No machine_off.png sprite is loaded.
    let snapshot = machine_snapshot(true);
    let camera = camera_zoom_16();
    let mut fb = FrameBuffer::new(32, 32).unwrap();
    renderer.draw(&snapshot, &camera, &mut fb).unwrap();
    let machine_color = Color {
        r: 100,
        g: 150,
        b: 200,
        a: 255,
    };
    let darkened = fb.pixel(24, 24).expect("center pixel of unpowered machine");
    assert!(darkened.r < machine_color.r);
    assert!(darkened.g < machine_color.g);
    assert!(darkened.b < machine_color.b);
    assert_ne!(
        darkened,
        Color {
            r: 0,
            g: 0,
            b: 0,
            a: 0
        }
    );

    // A powered machine shows the machine.png color.
    let snapshot = machine_snapshot(false);
    let mut fb = FrameBuffer::new(32, 32).unwrap();
    renderer.draw(&snapshot, &camera, &mut fb).unwrap();
    assert_eq!(fb.pixel(24, 24), Some(machine_color));
}

#[test]
fn load_tile_sprites_no_machine_off_no_warnings() {
    let dir = tempdir().unwrap();
    write_required_tile_sprites(dir.path());
    // No machine_off.png is written: it is optional, so no warning.
    let mut renderer = TilemapRenderer::new();
    let warnings = renderer.load_tile_sprites(dir.path(), Defs::builtin());
    assert!(
        warnings.is_empty(),
        "missing optional machine_off.png must not warn: {warnings:?}"
    );
}

/// With no sprites loaded, Space/Ground/Subfloor tiles draw their fallback
/// colors (#0B0D14, #6B5236, #3A3D44).
#[test]
fn space_ground_subfloor_draw_fallback_colors() {
    fn draw_tile(kind: TileKind) -> Color {
        let renderer = TilemapRenderer::new();
        let snapshot = RenderSnapshot {
            coats: Vec::new().into(),
            shapes: Vec::new().into(),
            paint: Vec::new().into(),
            ghosts: Vec::new(),
            marks: Vec::new(),
            screens: Default::default(),
            shots: Vec::new(),
            headings: Vec::new().into(),
            tiles: vec![kind].into(),
            width: 1,
            height: 1,
            player_position: None,
            player_facing: None,
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![].into(),
            ui: Vec::new(),
            tile_states: vec![None].into(),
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
            below: Vec::new().into(),
            depth: 0,
            see_depth: Vec::new().into(),
            roofs: Vec::new().into(),
            laid: Default::default(),
        };
        let camera = camera_zoom_16();
        let mut fb = FrameBuffer::new(32, 32).unwrap();
        renderer.draw(&snapshot, &camera, &mut fb).unwrap();
        fb.pixel(24, 24).expect("center pixel of single tile")
    }

    let space = draw_tile(TileKind::Space);
    assert_eq!(
        space,
        Color {
            r: 0x0B,
            g: 0x0D,
            b: 0x14,
            a: 255
        },
        "Space fallback color"
    );
    let ground = draw_tile(TileKind::Ground);
    assert_eq!(
        ground,
        Color {
            r: 0x6B,
            g: 0x52,
            b: 0x36,
            a: 255
        },
        "Ground fallback color"
    );
    let subfloor = draw_tile(TileKind::Subfloor);
    assert_eq!(
        subfloor,
        Color {
            r: 0x3A,
            g: 0x3D,
            b: 0x44,
            a: 255
        },
        "Subfloor fallback color"
    );
}

/// With a loaded test sprite for Space, the sprite is drawn instead of the
/// fallback color.
#[test]
fn space_tile_draws_loaded_sprite() {
    let mut renderer = TilemapRenderer::new();
    renderer.tile_sprites[TileVisual::Space.index()] = Some(HeadingImages::single(
        Sprite::new_test(16, 16, 255, 0, 0, 255),
    ));
    let snapshot = RenderSnapshot {
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
        headings: Vec::new().into(),
        tiles: vec![TileKind::Space].into(),
        width: 1,
        height: 1,
        player_position: None,
        player_facing: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![].into(),
        ui: Vec::new(),
        tile_states: vec![None].into(),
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
        below: Vec::new().into(),
        depth: 0,
        see_depth: Vec::new().into(),
        roofs: Vec::new().into(),
        laid: Default::default(),
    };
    let camera = camera_zoom_16();
    let mut fb = FrameBuffer::new(32, 32).unwrap();
    renderer.draw(&snapshot, &camera, &mut fb).unwrap();
    let red = Color {
        r: 255,
        g: 0,
        b: 0,
        a: 255,
    };
    assert_eq!(fb.pixel(24, 24), Some(red));
}

/// Replicates `render_demo_png`'s camera and reads pixel values from a
/// Space tile outside the hull and a floor tile inside it.
#[test]
fn demo_render_space_and_floor_pixels() {
    use crate::game::demo_scene::{STATION_MAX_X, STATION_MAX_Y, STATION_MIN_X, STATION_MIN_Y};

    let engine = GameEngine::new_demo_scene();
    let mut snapshot = crate::render::snapshot::build_snapshot(&engine);
    // This test checks the base fallback colours, so disable lighting
    // (every tile draws at level 15 / full brightness).
    snapshot.lighting_enabled = false;

    let tiles_w = (STATION_MAX_X - STATION_MIN_X + 1) as u32; // 53
    let tiles_h = (STATION_MAX_Y - STATION_MIN_Y + 1) as u32; // 37
    let zoom = Camera::fit_zoom(960, 720, tiles_w, tiles_h, 0.9);
    let mut cam = Camera::new(960, 720);
    let center_x = (STATION_MIN_X + STATION_MAX_X) as f32 / 2.0 + 0.5; // 90.5
    let center_y = (STATION_MIN_Y + STATION_MAX_Y) as f32 / 2.0 + 0.5; // 90.5
    cam.set_zoom(zoom);
    cam.set_position(center_x, center_y);

    let mut renderer = TilemapRenderer::new();
    // Load real assets so floor tiles draw floor.png; space tiles have no
    // sprite and draw their fallback color #0B0D14.
    let assets_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let _ = renderer.load_tile_sprites(&assets_root.join("sprites"), Defs::builtin());
    // This test checks the Space fallback colour, so it must not depend on
    // whether `space.png` is in the assets: drop any loaded Space sprite.
    renderer.tile_sprites[TileVisual::Space.index()] = None;

    let mut fb = FrameBuffer::new(960, 720).unwrap();
    renderer.draw(&snapshot, &cam, &mut fb).unwrap();

    // Space tile (100, 70) is outside the hull; its centre should be the
    // Space fallback color #0B0D14.
    let (sx, sy) = tile_screen_center(&cam, 100, 70);
    let space_px = fb.pixel(sx, sy).expect("space tile pixel");
    println!("Space tile (100,70) pixel at ({sx},{sy}): {:?}", space_px);
    assert_eq!(
        space_px,
        Color {
            r: 0x0B,
            g: 0x0D,
            b: 0x14,
            a: 255
        },
        "space tile should draw its fallback color"
    );

    // Floor tile (78, 98) is inside the hull.
    let (fx, fy) = tile_screen_center(&cam, 78, 98);
    let floor_px = fb.pixel(fx, fy).expect("floor tile pixel");
    println!("Floor tile (100,80) pixel at ({fx},{fy}): {:?}", floor_px);
}

/// Centre screen pixel of a tile under `cam`, matching the renderer's
/// rounded-edge fill rect.
fn tile_screen_center(cam: &Camera, tx: u32, ty: u32) -> (u32, u32) {
    let (sl, st) = cam.world_to_screen(tx as f32, ty as f32);
    let (sr, sb) = cam.world_to_screen((tx + 1) as f32, (ty + 1) as f32);
    (
        ((sl.round() as i32 + sr.round() as i32) / 2) as u32,
        ((st.round() as i32 + sb.round() as i32) / 2) as u32,
    )
}

fn tiles_snapshot(tiles: &[TileKind], width: u32, height: u32) -> RenderSnapshot {
    RenderSnapshot {
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
        headings: Vec::new().into(),
        tiles: tiles.to_vec().into(),
        width,
        height,
        player_position: None,
        player_facing: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![].into(),
        ui: Vec::new(),
        tile_states: vec![None; (width * height) as usize].into(),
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
        below: Vec::new().into(),
        depth: 0,
        see_depth: Vec::new().into(),
        roofs: Vec::new().into(),
        laid: Default::default(),
    }
}

/// Write a test image for every tile visual that must have one (each
/// non-optional visual with a sprite key), under `sprite_dir`.
fn write_required_tile_sprites(sprite_dir: &std::path::Path) {
    for visual in TileVisual::ALL {
        if visual.optional() {
            continue;
        }
        if let Some(key) = visual.sprite_key(Defs::builtin()) {
            let path = sprite_dir.join(format!("{key}.png"));
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            write_test_sprite(
                path.parent().unwrap(),
                path.file_name().unwrap().to_str().unwrap(),
            );
        }
    }
}

fn write_test_sprite(dir: &std::path::Path, name: &str) {
    let path = dir.join(name);
    let pixels: Vec<u8> = std::iter::repeat([10u8, 20, 30, 255])
        .flatten()
        .take(16 * 16 * 4)
        .collect();
    save_buffer(path, &pixels, 16, 16, image::ColorType::Rgba8).unwrap();
}

// --- Construction site overlay tests ---

const FLOOR_COLOR: Color = Color {
    r: 220,
    g: 215,
    b: 200,
    a: 255,
};
const OUTLINE_COLOR: Color = Color {
    r: 241,
    g: 196,
    b: 15,
    a: 255,
}; // #F1C40F
fn overlay_camera() -> Camera {
    // Position the camera so world (0, 0) maps to screen (0, 0): tile
    // (0, 0) then covers [0, 16) x [0, 16) at zoom 16.
    let mut camera = Camera::new(32, 32);
    camera.set_position(1.0, 1.0);
    camera.set_zoom(16.0);
    camera
}

fn fill_floor(fb: &mut FrameBuffer) {
    let _ = fb.fill_rect(0, 0, 32, 32, FLOOR_COLOR);
}

fn test_site() -> SiteView {
    SiteView {
        x: 0,
        y: 0,
        label: "Wall".to_string(),
        progress: 0,
        deconstruct: false,
    }
}

#[test]
fn draw_site_overlays_sprite_draws_opaque_pixels() {
    let mut fb = FrameBuffer::new(32, 32).unwrap();
    fill_floor(&mut fb);
    let cam = overlay_camera();
    let sprite = Sprite::new_test(16, 16, 255, 0, 0, 255); // opaque red
    draw_site_overlays(&[test_site()], &cam, &mut fb, Some(&sprite)).unwrap();

    // The opaque site.png sprite appears over the tile.
    assert_eq!(
        fb.pixel(8, 8),
        Some(Color {
            r: 255,
            g: 0,
            b: 0,
            a: 255
        })
    );
}

#[test]
fn draw_site_overlays_outline_when_no_sprite() {
    let mut fb = FrameBuffer::new(32, 32).unwrap();
    fill_floor(&mut fb);
    let cam = overlay_camera();
    draw_site_overlays(&[test_site()], &cam, &mut fb, None).unwrap();

    assert_eq!(fb.pixel(0, 0), Some(OUTLINE_COLOR));
    assert_eq!(fb.pixel(15, 0), Some(OUTLINE_COLOR));
    assert_eq!(fb.pixel(0, 15), Some(OUTLINE_COLOR));
    assert_eq!(fb.pixel(15, 15), Some(OUTLINE_COLOR));
}

#[test]
fn draw_site_overlays_alpha_blends_transparent_centre() {
    // site.png is mostly transparent: an alpha-blended overlay must leave
    // the floor visible at the sprite's transparent centre and draw only
    // the opaque border on top of the tile.
    let mut fb = FrameBuffer::new(32, 32).unwrap();
    fill_floor(&mut fb);
    let cam = overlay_camera();
    let sprite = Sprite::new_test_fn(16, 16, |col, row| {
        if col == 0 || col == 15 || row == 0 || row == 15 {
            [0, 0, 255, 255] // opaque blue border
        } else {
            [0, 0, 0, 0] // transparent centre
        }
    });
    draw_site_overlays(&[test_site()], &cam, &mut fb, Some(&sprite)).unwrap();

    // Centre pixel still shows the floor colour (alpha-0 blends through).
    assert_eq!(fb.pixel(8, 8), Some(FLOOR_COLOR));
    // Border pixel is the overlay's colour (alpha-255 overwrites).
    assert_eq!(
        fb.pixel(0, 8),
        Some(Color {
            r: 0,
            g: 0,
            b: 255,
            a: 255
        })
    );
}

/// A 16x16 sprite, red on its left half and blue on its right.
fn red_left_blue_right() -> Sprite {
    Sprite::new_test_fn(16, 16, |x, _| {
        if x < 8 {
            [255, 0, 0, 255]
        } else {
            [0, 0, 255, 255]
        }
    })
}

/// One machine tile at `heading`, powered.
fn turned_machine(heading: Heading) -> RenderSnapshot {
    RenderSnapshot {
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
        headings: vec![heading].into(),
        ..machine_snapshot(false)
    }
}

/// The left and right pixels of tile (0, 0) at zoom 16 (it covers screen
/// columns 16 to 31).
fn left_and_right(renderer: &TilemapRenderer, snapshot: &RenderSnapshot) -> (Color, Color) {
    let mut fb = FrameBuffer::new(32, 32).unwrap();
    renderer.draw(snapshot, &camera_zoom_16(), &mut fb).unwrap();
    (fb.pixel(18, 24).unwrap(), fb.pixel(29, 24).unwrap())
}

const RED: Color = Color {
    r: 255,
    g: 0,
    b: 0,
    a: 255,
};
const BLUE: Color = Color {
    r: 0,
    g: 0,
    b: 255,
    a: 255,
};

#[test]
fn a_turned_tile_draws_the_image_for_its_heading() {
    let mut renderer = TilemapRenderer::new();
    renderer.set_tile_images(
        TileVisual::Machine,
        HeadingImages::new(red_sprite(), Some(blue_sprite()), None, None),
    );
    assert_eq!(draw_centre(&renderer, &turned_machine(Heading::N)), BLUE);
    assert_eq!(
        draw_centre(&renderer, &turned_machine(Heading::E)),
        RED,
        "no east image: the south one"
    );
    assert_eq!(
        draw_centre(&renderer, &machine_snapshot(false)),
        RED,
        "no headings listed: south"
    );
}

#[test]
fn a_west_tile_draws_the_east_image_mirrored() {
    let mut renderer = TilemapRenderer::new();
    renderer.set_tile_images(
        TileVisual::Machine,
        HeadingImages::new(red_sprite(), None, Some(red_left_blue_right()), None),
    );
    assert_eq!(
        left_and_right(&renderer, &turned_machine(Heading::E)),
        (RED, BLUE)
    );
    assert_eq!(
        left_and_right(&renderer, &turned_machine(Heading::W)),
        (BLUE, RED)
    );
}

#[test]
fn tile_look_names_the_heading_image_and_the_mirror() {
    let mut renderer = TilemapRenderer::new();
    renderer.set_tile_images(
        TileVisual::Machine,
        HeadingImages::new(red_sprite(), None, Some(blue_sprite()), None),
    );
    let look = renderer.tile_look(&turned_machine(Heading::W), 0, 0, &HashSet::new());
    assert_eq!(
        look.source,
        TileSource::Sprite(SpriteSlot::Tile(TileVisual::Machine, Heading::E))
    );
    assert!(look.flip_x);
}

#[test]
fn kinds_drawn_per_heading_load_their_heading_images() {
    let tiles = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/sprites");
    let mut renderer = TilemapRenderer::new();
    renderer.load_tile_sprites(&tiles, Defs::builtin());
    for visual in [
        TileVisual::Machine,
        TileVisual::MachineOff,
        TileVisual::Refinery,
        TileVisual::RefineryOff,
        TileVisual::Fabricator,
        TileVisual::FabricatorOff,
        TileVisual::Telescope,
        TileVisual::PassiveRadar,
        TileVisual::ActiveRadar,
        TileVisual::SensorConsole,
        TileVisual::SensorConsoleOff,
        TileVisual::Helm,
    ] {
        for heading in [Heading::S, Heading::N, Heading::E] {
            assert!(
                renderer.tile_image(visual, heading).is_some(),
                "{visual:?} {heading:?}"
            );
        }
        assert!(
            renderer.tile_image(visual, Heading::W).is_none(),
            "{visual:?} mirrors west"
        );
    }
    // A kind not drawn per heading keeps its single image.
    assert!(renderer.tile_image(TileVisual::Wall, Heading::N).is_none());
}

#[test]
fn space_over_a_room_draws_nothing_and_the_room_below_draws_its_roof() {
    use crate::game::world::Position;
    use crate::game::{GameEngine, GridId};
    let mut engine = GameEngine::new_demo_scene();
    let player = engine.player().unwrap();
    let (dx, dy) = crate::game::demo_levels::UPPER_DECK.min;
    *engine.ecs.get_mut::<Position>(player).unwrap() =
        Position::new(GridId::PRIMARY, dx + 2, dy + 2, 1);
    let snapshot = crate::render::snapshot::build_snapshot(&engine);
    let renderer = TilemapRenderer::new();
    let none = HashSet::new();
    // Engineering's machine on level 0, under Space on level +1.
    let top = renderer.tile_look(&snapshot, 76, 95, &none);
    assert_eq!(top.source, TileSource::Nothing);
    let roof = renderer.tile_look(&snapshot.below[0], 76, 95, &none);
    assert_eq!(roof.source, TileSource::Style(renderer.roof_style));
    // Plain space, seeing nothing below, still draws as space.
    let space = renderer.tile_look(&snapshot, 2, 2, &none);
    assert_ne!(space.source, TileSource::Nothing);
}
