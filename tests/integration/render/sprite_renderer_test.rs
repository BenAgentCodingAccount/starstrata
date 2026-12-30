//! SpriteRenderer public API integration tests.
//!
//! Moved from `src/render/graphics/sprite_renderer/` inline `#[cfg(test)]`
//! module. Uses only the public `SpriteRenderer`, `SpriteLoader`, `Camera`,
//! `FrameBuffer`, and `RenderEntity` API.
//!
//! NOTE: `new_is_empty` accesses the private `sprites` field and remains
//! inline in `src/render/graphics/sprite_renderer/`.

use image::ImageBuffer;
use starstrata::game::heading::Heading;
use starstrata::render::atmos_colors::AtmosOverlayMode;
use starstrata::render::graphics::camera::Camera;
use starstrata::render::graphics::framebuffer::FrameBuffer;
use starstrata::render::graphics::heading_images::HeadingImages;
use starstrata::render::graphics::sprite_loader::SpriteLoader;
use starstrata::render::graphics::sprite_renderer::SpriteRenderer;
use starstrata::render::snapshot::{
    AtmosView, PowerView, RenderEntity, RenderSnapshot, SpriteLayers,
};
use std::sync::atomic::{AtomicUsize, Ordering};

fn make_test_sprite() -> starstrata::render::graphics::sprite_loader::Sprite {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "sprite_renderer_test_sprite_{}_{n}.png",
        std::process::id()
    ));
    let img: ImageBuffer<image::Rgba<u8>, Vec<u8>> =
        ImageBuffer::from_fn(2, 2, |_, _| image::Rgba([255, 0, 0, 255]));
    img.save(&path).expect("test fixture png write");
    let sprite = SpriteLoader::load_sprite(&path).expect("load test sprite");
    let _ = std::fs::remove_file(&path);
    sprite
}

fn make_flip_test_sprite() -> starstrata::render::graphics::sprite_loader::Sprite {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "sprite_renderer_test_flip_{}_{n}.png",
        std::process::id()
    ));
    // Create a 4x4 sprite: left half (columns 0-1) red, right half (columns 2-3) blue
    // At scale 0.5 (default size_tiles=1x1, zoom=1.0), this becomes 2x2 pixels
    // so we can see both colors
    let img: ImageBuffer<image::Rgba<u8>, Vec<u8>> = ImageBuffer::from_fn(4, 4, |x, _| {
        if x < 2 {
            image::Rgba([255, 0, 0, 255]) // Red on left half
        } else {
            image::Rgba([0, 0, 255, 255]) // Blue on right half
        }
    });
    img.save(&path).expect("test fixture png write");
    let sprite = SpriteLoader::load_sprite(&path).expect("load test sprite");
    eprintln!("Loaded flip sprite: {}x{}", sprite.width(), sprite.height());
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
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
        headings: Vec::new().into(),
        tiles: vec![].into(),
        width: 0,
        height: 0,
        player_position: None,
        player_facing: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![RenderEntity {
            spot: Default::default(),
            lying: None,
            sprite: 1,
            glyph: '?',
            position: (0, 0),
            layer: 0,
            tint: (255, 255, 255, 255),
            heading: Heading::S,
            footprint: (1, 1),
            layers: SpriteLayers::NONE,
        }]
        .into(),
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
    };

    assert!(renderer.draw(&snapshot, &camera, &mut fb).is_ok());
    let pixel = fb.pixel(4, 4).expect("center pixel in bounds");
    assert_eq!(pixel.r, 255);
    assert_eq!(pixel.g, 0);
    assert_eq!(pixel.b, 0);
    assert_eq!(pixel.a, 255);
}

#[test]
fn sprite_renderer_draws_magenta_for_unregistered_sprite() {
    let renderer = SpriteRenderer::new();
    let mut fb = FrameBuffer::new(8, 8).unwrap();
    // Camera centered on the entity at (0,0) so it maps to screen center (4,4)
    let mut camera = Camera::new(8, 8);
    camera.set_position(0.5, 0.5);

    let snapshot = RenderSnapshot {
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
        headings: Vec::new().into(),
        tiles: vec![].into(),
        width: 0,
        height: 0,
        player_position: None,
        player_facing: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![RenderEntity {
            spot: Default::default(),
            lying: None,
            sprite: 999,
            glyph: '?',
            position: (0, 0),
            layer: 0,
            tint: (255, 255, 255, 255),
            heading: Heading::S,
            footprint: (1, 1),
            layers: SpriteLayers::NONE,
        }]
        .into(),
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
    };

    assert!(renderer.draw(&snapshot, &camera, &mut fb).is_ok());
    // Magenta (#FF00FF) should be drawn at the entity's screen position.
    // Entity at (0,0) with camera at (0.5,0.5) zoom 1.0 -> screen (0,0) is top-left of tile
    // Actually, entity at (0,0) -> world (0.5, 0.5), camera at (0.5, 0.5) zoom 1.0
    // world_to_screen(0.5, 0.5) = (0, 0) in screen coords relative to viewport center
    // But Camera::world_to_screen returns absolute screen coords:
    // screen_x = (0.5 - 0.5) * 1 + 4 = 4
    // screen_y = (0.5 - 0.5) * 1 + 4 = 4
    // Then draw_sprite_scaled centers the 1x1 magenta square at (4,4)
    // So magenta should be at framebuffer[4][4] = index (4*8+4)*4 = 144
    let bytes = fb.as_bytes();
    let idx = (4 * 8 + 4) * 4;
    assert_eq!(bytes[idx], 255, "R at (4,4)");
    assert_eq!(bytes[idx + 1], 0, "G at (4,4)");
    assert_eq!(bytes[idx + 2], 255, "B at (4,4)");
    assert_eq!(bytes[idx + 3], 255, "A at (4,4)");
    // Rest should be transparent black (except the magenta pixel)
    for (i, &b) in bytes.iter().enumerate() {
        if i == idx || i == idx + 1 || i == idx + 2 || i == idx + 3 {
            continue;
        }
        assert_eq!(b, 0, "byte {i} should be 0");
    }
}

#[test]
fn sprite_renderer_draws_west_as_mirrored_east() {
    // The east image is a 4x4 sprite: left half (columns 0-1) red, right
    // half (columns 2-3) blue. South is a plain red test sprite. Registered with
    // size_tiles=(2, 2), so at zoom 1.0 it draws as 2x2 pixels.
    let east = make_flip_test_sprite();
    let south = make_test_sprite();

    let mut renderer = SpriteRenderer::new();
    renderer.register_images(
        1,
        HeadingImages::new(south, None, Some(east), None),
        starstrata::render::graphics::sprite_renderer::SpriteDef {
            size_tiles: (2.0, 2.0),
            anchor: (0.5, 1.0),
        },
    );

    // Facing east: the east image as drawn, red on the left, blue on the right.
    let mut fb = FrameBuffer::new(8, 8).unwrap();
    let mut camera = Camera::new(8, 8);
    camera.set_position(0.0, 0.0);

    let snapshot = RenderSnapshot {
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
        headings: Vec::new().into(),
        tiles: vec![].into(),
        width: 0,
        height: 0,
        player_position: None,
        player_facing: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![RenderEntity {
            spot: Default::default(),
            lying: None,
            sprite: 1,
            glyph: '?',
            position: (0, 0),
            layer: 0,
            tint: (255, 255, 255, 255),
            heading: Heading::E,
            footprint: (1, 1),
            layers: SpriteLayers::NONE,
        }]
        .into(),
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
    };

    assert!(renderer.draw(&snapshot, &camera, &mut fb).is_ok());

    // At zoom 1.0 with size_tiles=(2,2), the 4x4 sprite is drawn at 2x2 pixels
    // centered at screen_x=4, screen_y=4 (anchor bottom-center)
    // So it covers pixels (4,3), (5,3), (4,4), (5,4)
    // Left column (x=4) should be red, right column (x=5) should be blue
    let left_pixel = fb.pixel(4, 3).unwrap();
    let right_pixel = fb.pixel(5, 3).unwrap();
    assert_eq!(left_pixel, (255, 0, 0, 255).into(), "east image, left red");
    assert_eq!(
        right_pixel,
        (0, 0, 255, 255).into(),
        "east image, right blue"
    );

    // Facing west: no west image, so the east one mirrored.
    let mut fb2 = FrameBuffer::new(8, 8).unwrap();
    let snapshot_flipped = RenderSnapshot {
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
        entities: vec![RenderEntity {
            spot: Default::default(),
            lying: None,
            sprite: 1,
            glyph: '?',
            position: (0, 0),
            layer: 0,
            tint: (255, 255, 255, 255),
            heading: Heading::W,
            footprint: (1, 1),
            layers: SpriteLayers::NONE,
        }]
        .into(),
        ..snapshot
    };

    assert!(renderer.draw(&snapshot_flipped, &camera, &mut fb2).is_ok());

    // Mirrored: blue on the left, red on the right.
    let left_pixel_flipped = fb2.pixel(4, 3).unwrap();
    let right_pixel_flipped = fb2.pixel(5, 3).unwrap();
    assert_eq!(
        left_pixel_flipped,
        (0, 0, 255, 255).into(),
        "mirrored east, left blue"
    );
    assert_eq!(
        right_pixel_flipped,
        (255, 0, 0, 255).into(),
        "mirrored east, right red"
    );
}
