//! Tests for UI drawing, including WorldDots rendering.

use starstrata::render::graphics::camera::Camera;
use starstrata::render::graphics::font_renderer::FontRenderer;
use starstrata::render::graphics::framebuffer::{Color, FrameBuffer};
use starstrata::render::graphics::ui_draw::draw_ui;
use starstrata::render::ui::UiElement;

fn make_font() -> FontRenderer {
    let font_bytes = include_bytes!("../../../assets/fonts/default.ttf");
    FontRenderer::new(font_bytes).unwrap()
}

#[test]
fn world_dots_draws_at_tile_center() {
    // A dot at tile (2, 2) at zoom 16 should draw at the center of a 400x200 buffer
    // Camera at (2.5, 2.5), zoom 16, buffer 400x200
    // world_to_screen(2.5, 2.5) = (200, 100) -> center of buffer
    let mut camera = Camera::new(400, 200);
    camera.set_position(2.5, 2.5);
    camera.set_zoom(16.0);

    let mut fb = FrameBuffer::new(400, 200).unwrap();
    // Seed the buffer with opaque black so "unchanged outside the dot" is
    // checkable against a known color.
    fb.fill_rect(
        0,
        0,
        400,
        200,
        Color {
            r: 0,
            g: 0,
            b: 0,
            a: 255,
        },
    )
    .unwrap();
    let mut font = make_font();

    let dots = UiElement::WorldDots {
        tiles: vec![(2, 2)],
        color: (255, 0, 0, 255), // Red, fully opaque
    };

    draw_ui(&[dots], &camera, &mut font, &mut fb, None).unwrap();

    // dot_size = (16/4).max(2) = 4, half = 2
    // dx = 200 - 2 = 198, dy = 100 - 2 = 98
    // Dot covers pixels (198, 98) to (201, 101) inclusive
    let center_color = fb.pixel(200, 100).unwrap();
    assert_eq!(
        center_color,
        (255, 0, 0, 255).into(),
        "Dot should be at buffer center"
    );

    // A pixel outside the dot is unchanged (opaque black)
    let outside_color = fb.pixel(0, 0).unwrap();
    assert_eq!(
        outside_color,
        (0, 0, 0, 255).into(),
        "Outside should be unchanged"
    );
}

#[test]
fn world_dots_alpha_blending() {
    // Test that alpha blending works - a semi-transparent dot over white background
    let mut camera = Camera::new(100, 100);
    camera.set_position(1.5, 1.5);
    camera.set_zoom(16.0);

    let mut fb = FrameBuffer::new(100, 100).unwrap();
    // Fill with white
    fb.fill_rect(
        0,
        0,
        100,
        100,
        Color {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        },
    )
    .unwrap();
    let mut font = make_font();

    // Semi-transparent red dot (alpha = 128)
    let dots = UiElement::WorldDots {
        tiles: vec![(1, 1)],
        color: (255, 0, 0, 128),
    };

    draw_ui(&[dots], &camera, &mut font, &mut fb, None).unwrap();

    // The center should be a blend of red and white
    let center_color = fb.pixel(50, 50).unwrap();
    // Red: 255 * 0.5 + 255 * 0.5 = 255
    // Green: 0 * 0.5 + 255 * 0.5 = 127
    // Blue: 0 * 0.5 + 255 * 0.5 = 127
    assert!(center_color.r > 200, "Red channel should be high");
    assert!(
        center_color.g > 100 && center_color.g < 200,
        "Green should be blended"
    );
    assert!(
        center_color.b > 100 && center_color.b < 200,
        "Blue should be blended"
    );
}

#[test]
fn world_dots_clipped_off_screen_left() {
    // A dot at tile (0, 0) with camera at (5.5, 5.5) zoom 16
    // world_to_screen(0.5, 0.5) with camera at (5.5, 5.5) zoom 16:
    // screen_x = (0.5 - 5.5) * 16 + 50 = -80 + 50 = -30 (for 100x100 buffer)
    let mut camera = Camera::new(100, 100);
    camera.set_position(5.5, 5.5);
    camera.set_zoom(16.0);

    let mut fb = FrameBuffer::new(100, 100).unwrap();
    fb.fill_rect(
        0,
        0,
        100,
        100,
        Color {
            r: 0,
            g: 0,
            b: 0,
            a: 255,
        },
    )
    .unwrap();
    let mut font = make_font();

    let dots = UiElement::WorldDots {
        tiles: vec![(0, 0)],
        color: (255, 0, 0, 255),
    };

    draw_ui(&[dots], &camera, &mut font, &mut fb, None).unwrap();

    // The dot is fully off-screen (dx = -32, covers -32..-29), so blend_rect
    // clips it to nothing and column 0 is unchanged.
    let color = fb.pixel(0, 0).unwrap();
    assert_eq!(
        color,
        (0, 0, 0, 255).into(),
        "Off-screen dot should not affect buffer"
    );
}

#[test]
fn world_dots_clipped_off_screen_right() {
    // A dot at tile (10, 10) with camera at (5.5, 5.5) zoom 16
    // world_to_screen(10.5, 10.5) with camera at (5.5, 5.5) zoom 16:
    // screen_x = (10.5 - 5.5) * 16 + 50 = 80 + 50 = 130 (for 100 width)
    let mut camera = Camera::new(100, 100);
    camera.set_position(5.5, 5.5);
    camera.set_zoom(16.0);

    let mut fb = FrameBuffer::new(100, 100).unwrap();
    fb.fill_rect(
        0,
        0,
        100,
        100,
        Color {
            r: 0,
            g: 0,
            b: 0,
            a: 255,
        },
    )
    .unwrap();
    let mut font = make_font();

    let dots = UiElement::WorldDots {
        tiles: vec![(10, 10)],
        color: (255, 0, 0, 255),
    };

    draw_ui(&[dots], &camera, &mut font, &mut fb, None).unwrap();

    // The dot is fully off-screen (dx = 128, covers 128..131 for 100 width),
    // so blend_rect clips it to nothing.
    let color = fb.pixel(99, 50).unwrap();
    assert_eq!(
        color,
        (0, 0, 0, 255).into(),
        "Off-screen dot should not affect buffer"
    );
}

#[test]
fn world_dots_drawn_behind_panel() {
    // Test that WorldDots drawn before a Panel are behind it
    // First push WorldDots, then push a Panel covering the same area
    let mut camera = Camera::new(100, 100);
    camera.set_position(1.5, 1.5);
    camera.set_zoom(16.0);

    let mut fb = FrameBuffer::new(100, 100).unwrap();
    let mut font = make_font();

    let dots = UiElement::WorldDots {
        tiles: vec![(1, 1)],
        color: (255, 0, 0, 255), // Red
    };
    let panel = UiElement::Panel {
        x: 48,
        y: 48,
        w: 4,
        h: 4,
        fill: (0, 255, 0, 255), // Green
    };

    // Draw dots first, then panel - panel should cover dots
    draw_ui(&[dots, panel], &camera, &mut font, &mut fb, None).unwrap();

    // The center should be green (panel color), not red (dot color)
    let center_color = fb.pixel(50, 50).unwrap();
    assert_eq!(
        center_color,
        (0, 255, 0, 255).into(),
        "Panel should cover dots"
    );
}
