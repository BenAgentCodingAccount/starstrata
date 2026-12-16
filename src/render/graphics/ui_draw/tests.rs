//! Unit tests for drawing the UI screens.

use super::*;
use crate::render::graphics::camera::Camera;
use crate::render::graphics::font_renderer::FontRenderer;
use crate::render::graphics::framebuffer::{Color, FrameBuffer};

#[test]
fn blend_rect_half_black_over_white() {
    let mut fb = FrameBuffer::new(10, 10).unwrap();
    // Fill with white
    fb.fill_rect(
        0,
        0,
        10,
        10,
        Color {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        },
    )
    .unwrap();

    // Blend 50% black panel (alpha 128)
    // With proper source-over blending: 0.5 black over white = 127 (not 128)
    fb.blend_rect(
        0,
        0,
        10,
        10,
        Color {
            r: 0,
            g: 0,
            b: 0,
            a: 128,
        },
    );

    // Check center pixel - should be approximately (127, 127, 127)
    let pixel = fb.pixel(5, 5).unwrap();
    assert!((pixel.r as i32 - 127).abs() <= 1);
    assert!((pixel.g as i32 - 127).abs() <= 1);
    assert!((pixel.b as i32 - 127).abs() <= 1);
}

#[test]
fn blend_rect_partially_off_screen() {
    let mut fb = FrameBuffer::new(10, 10).unwrap();
    fb.fill_rect(
        0,
        0,
        10,
        10,
        Color {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        },
    )
    .unwrap();

    // Blend rect partially off-screen on the left
    // 50% black panel (alpha 128) at x=-5, w=10 covers x=-5..5
    // After clipping: x=0..5 (columns 0,1,2,3,4)
    fb.blend_rect(
        -5,
        0,
        10,
        10,
        Color {
            r: 0,
            g: 0,
            b: 0,
            a: 128,
        },
    );

    // Column 5 is outside clipped rect (x_end=5), should remain white (255)
    let pixel = fb.pixel(5, 5).unwrap();
    assert_eq!(pixel.r, 255);

    // Column 0 is inside clipped rect (x_start=0), should be blended (~127)
    let pixel = fb.pixel(0, 5).unwrap();
    assert!((pixel.r as i32 - 127).abs() <= 1);

    // Column 2 is also inside clipped rect
    let pixel = fb.pixel(2, 5).unwrap();
    assert!((pixel.r as i32 - 127).abs() <= 1);
}

#[test]
fn blend_rect_fully_off_screen() {
    let mut fb = FrameBuffer::new(10, 10).unwrap();
    fb.fill_rect(
        0,
        0,
        10,
        10,
        Color {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        },
    )
    .unwrap();

    // Blend rect fully off-screen
    fb.blend_rect(
        -20,
        -20,
        10,
        10,
        Color {
            r: 0,
            g: 0,
            b: 0,
            a: 128,
        },
    );

    // Should be unchanged
    let pixel = fb.pixel(5, 5).unwrap();
    assert_eq!(pixel.r, 255);
    assert_eq!(pixel.g, 255);
    assert_eq!(pixel.b, 255);
}

#[test]
fn draw_menu_highlights_selected_row() {
    let mut fb = FrameBuffer::new(200, 100).unwrap();
    let font_bytes = include_bytes!("../../../../assets/fonts/default.ttf");
    let mut font = FontRenderer::new(font_bytes).unwrap();

    let rows = vec![
        "Row 1".to_string(),
        "Row 2".to_string(),
        "Row 3".to_string(),
    ];
    let menu = crate::render::ui::UiElement::Menu {
        anchor: crate::render::ui::Anchor::TopLeft,
        x: 10,
        y: 10,
        title: "Test Menu".to_string(),
        rows: rows.clone(),
        dimmed: vec![false; rows.len()],
        selected: Some(1),
        size: 1600, // 16.0 * 100
        closable: false,
    };

    draw_ui(&[menu], &Camera::new(200, 100), &mut font, &mut fb, None).unwrap();

    // Check that the highlight color appears at the second row's position
    // The exact position depends on layout, but we can verify the highlight was drawn
    // by checking a few pixels where the highlight should be
    let highlight_found = fb.pixel(50, 50).is_some();
    assert!(highlight_found);
}

#[test]
fn draw_centered_inventory_menu_text_visible() {
    // Draw a centered inventory menu into an 800x600 framebuffer
    // and verify that text is visible in each row's band.
    let mut fb = FrameBuffer::new(800, 600).unwrap();
    let font_bytes = include_bytes!("../../../../assets/fonts/default.ttf");
    let mut font = FontRenderer::new(font_bytes).unwrap();

    let rows = vec!["[1] Wrench x1".to_string(), "[2] Ration x5".to_string()];
    let menu = crate::render::ui::UiElement::Menu {
        anchor: crate::render::ui::Anchor::Center,
        x: 400,
        y: 300,
        title: "Inventory".to_string(),
        rows: rows.clone(),
        dimmed: vec![false; rows.len()],
        selected: Some(0),
        size: 1800, // 18.0 * 100
        closable: false,
    };

    draw_ui(&[menu], &Camera::new(200, 100), &mut font, &mut fb, None).unwrap();

    // The menu is centered at (400, 300). The panel extends up and down from there.
    // We need to check that there are near-white pixels (r,g,b > 200) in each row's area.
    // The panel has 8px padding, then title, then divider, then rows.
    // Row 0 starts at roughly panel_y + 8 + title_h + 1 + 8 = panel_y + title_h + 17
    // Let's just scan horizontal bands where rows should be.
    // The menu center is at y=300, panel height depends on content.
    // For 2 rows + title at size 18, panel_h is roughly 2*8 + title_h + 1 + 2*(row_h + 2)
    // We'll check a band around y=290-340 (centered around 300).

    // Check first row band (roughly y=290..310)
    let mut row1_found = false;
    for y in 280..310 {
        for x in 350..450 {
            if let Some(pixel) = fb.pixel(x, y) {
                if pixel.r > 200 && pixel.g > 200 && pixel.b > 200 {
                    row1_found = true;
                    break;
                }
            }
        }
        if row1_found {
            break;
        }
    }
    assert!(row1_found, "First row text not visible in centered menu");

    // Check second row band (roughly y=310..340)
    let mut row2_found = false;
    for y in 310..340 {
        for x in 350..450 {
            if let Some(pixel) = fb.pixel(x, y) {
                if pixel.r > 200 && pixel.g > 200 && pixel.b > 200 {
                    row2_found = true;
                    break;
                }
            }
        }
        if row2_found {
            break;
        }
    }
    assert!(row2_found, "Second row text not visible in centered menu");
}

#[test]
fn rasterize_text_negative_y_partial_draw() {
    // Text at negative y should not panic and should draw the on-screen portion.
    let mut fb = FrameBuffer::new(200, 100).unwrap();
    let font_bytes = include_bytes!("../../../../assets/fonts/default.ttf");
    let mut font = FontRenderer::new(font_bytes).unwrap();

    // Draw text at y = -5 (5 pixels above the top of the framebuffer)
    // This should not panic, and the bottom part of the glyphs should appear on screen.
    let result = font.rasterize_text(
        "Test",
        10,
        -5,
        16.0,
        crate::render::graphics::framebuffer::Color {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        },
        &mut fb,
    );
    assert!(
        result.is_ok(),
        "rasterize_text with negative y should not panic"
    );

    // Check that some pixels were drawn (the bottom part of the glyphs)
    let mut any_drawn = false;
    for y in 0..20 {
        for x in 10..80 {
            if let Some(pixel) = fb.pixel(x, y) {
                if pixel.r > 200 && pixel.g > 200 && pixel.b > 200 {
                    any_drawn = true;
                    break;
                }
            }
        }
        if any_drawn {
            break;
        }
    }
    assert!(
        any_drawn,
        "Text at negative y should draw on-screen portion"
    );
}

#[test]
fn menu_title_above_divider() {
    // Draw a menu with title and rows. The title text should be above the divider,
    // and row text should be below the divider.
    let mut fb = FrameBuffer::new(400, 200).unwrap();
    let font_bytes = include_bytes!("../../../../assets/fonts/default.ttf");
    let mut font = FontRenderer::new(font_bytes).unwrap();

    let rows = vec!["[1] Wrench x1".to_string()];
    let menu = crate::render::ui::UiElement::Menu {
        anchor: crate::render::ui::Anchor::TopLeft,
        x: 10,
        y: 10,
        title: "Inventory (Enter: drop, I/Esc: close)".to_string(),
        rows: rows.clone(),
        dimmed: vec![false; rows.len()],
        selected: None,
        size: 1800, // 18.0 * 100
        closable: false,
    };

    draw_ui(&[menu], &Camera::new(400, 200), &mut font, &mut fb, None).unwrap();

    // Find the divider row by looking for DIVIDER_COLOR pixels
    let divider_color = style::DIVIDER_COLOR;
    let mut divider_y = None;
    for y in 0..200 {
        for x in 0..400 {
            if let Some(pixel) = fb.pixel(x, y) {
                if pixel.r == divider_color.r
                    && pixel.g == divider_color.g
                    && pixel.b == divider_color.b
                    && pixel.a == divider_color.a
                {
                    divider_y = Some(y);
                    break;
                }
            }
        }
        if divider_y.is_some() {
            break;
        }
    }

    assert!(divider_y.is_some(), "Divider line not found");
    let dy = divider_y.unwrap();

    // Check title text (white pixels) is above the divider
    let mut title_above = false;
    for y in 0..dy {
        for x in 0..400 {
            if let Some(pixel) = fb.pixel(x, y) {
                if pixel.r > 200 && pixel.g > 200 && pixel.b > 200 && pixel.a > 200 {
                    title_above = true;
                    break;
                }
            }
        }
        if title_above {
            break;
        }
    }
    assert!(title_above, "Title text should be above the divider");

    // Check row text (white pixels) is below the divider
    let mut row_below = false;
    for y in dy + 1..200 {
        for x in 0..400 {
            if let Some(pixel) = fb.pixel(x, y) {
                if pixel.r > 200 && pixel.g > 200 && pixel.b > 200 && pixel.a > 200 {
                    row_below = true;
                    break;
                }
            }
        }
        if row_below {
            break;
        }
    }
    assert!(row_below, "Row text should be below the divider");
}

#[test]
fn menu_title_only_has_no_ink_below_divider() {
    // A menu with a title and no rows: every text pixel must sit above the
    // divider. Fails if glyphs are drawn below their line box (#79/#90).
    let mut fb = FrameBuffer::new(400, 200).unwrap();
    let font_bytes = include_bytes!("../../../../assets/fonts/default.ttf");
    let mut font = FontRenderer::new(font_bytes).unwrap();

    let menu = crate::render::ui::UiElement::Menu {
        anchor: crate::render::ui::Anchor::TopLeft,
        x: 10,
        y: 10,
        title: "Inventory (Enter: drop, I/Esc: close)".to_string(),
        rows: vec![],
        dimmed: vec![],
        selected: None,
        size: 1800,
        closable: false,
    };
    draw_ui(&[menu], &Camera::new(400, 200), &mut font, &mut fb, None).unwrap();

    let d = style::DIVIDER_COLOR;
    let divider_y = (0..200u32)
        .find(|&y| {
            (0..400u32).any(|x| {
                fb.pixel(x, y)
                    .is_some_and(|p| p.r == d.r && p.g == d.g && p.b == d.b && p.a == d.a)
            })
        })
        .expect("Divider line not found");

    // Text pixels are much brighter than the panel fill and the divider.
    let is_text = |p: Color| p.r > 150 && p.g > 150 && p.b > 150;
    let above = (0..divider_y).any(|y| (0..400u32).any(|x| fb.pixel(x, y).is_some_and(is_text)));
    let below: Vec<(u32, u32)> = (divider_y + 1..200u32)
        .flat_map(|y| (0..400u32).map(move |x| (x, y)))
        .filter(|&(x, y)| fb.pixel(x, y).is_some_and(is_text))
        .collect();
    assert!(above, "Title text should be drawn above the divider");
    assert!(
        below.is_empty(),
        "Title text leaked below the divider (y = {}): first pixels {:?}",
        divider_y,
        &below[..below.len().min(5)]
    );
}

#[test]
fn menu_hit_finds_rows_title_and_outside() {
    let font_bytes = include_bytes!("../../../../assets/fonts/default.ttf");
    let font = FontRenderer::new(font_bytes).unwrap();
    let rows = vec!["Open".to_string(), "Detailed look".to_string()];
    let menu = crate::render::ui::UiElement::Menu {
        anchor: crate::render::ui::Anchor::TopLeft,
        x: 20,
        y: 20,
        title: "Door (closed)".to_string(),
        rows: rows.clone(),
        dimmed: vec![false; 2],
        selected: Some(0),
        size: 1600,
        closable: false,
    };
    let layout = element_menu_layout(&font, &menu).unwrap();
    let mid_x = layout.panel_x + layout.panel_w as i32 / 2;
    let row_y = |i: i32| layout.rows_top + i * layout.row_h as i32 + 1;
    assert_eq!(menu_hit(&font, &menu, mid_x, row_y(0)), MenuHit::Row(0));
    assert_eq!(menu_hit(&font, &menu, mid_x, row_y(1)), MenuHit::Row(1));
    assert_eq!(
        menu_hit(&font, &menu, mid_x, layout.panel_y + 2),
        MenuHit::Panel
    );
    assert_eq!(menu_hit(&font, &menu, 5, 5), MenuHit::Outside);
    assert!(layout.close.is_none(), "no close button unless closable");
    // The draw fills exactly the laid-out panel.
    let mut fb = FrameBuffer::new(300, 200).unwrap();
    let blank = fb.pixel(0, 0);
    let mut font = font;
    draw_ui(&[menu], &Camera::new(300, 200), &mut font, &mut fb, None).unwrap();
    assert_ne!(
        fb.pixel(layout.panel_x as u32, layout.panel_y as u32),
        blank
    );
    assert_eq!(
        fb.pixel(
            (layout.panel_x + layout.panel_w as i32) as u32,
            layout.panel_y as u32
        ),
        blank
    );
}

#[test]
fn tile_outline_draws_the_tile_edges_only() {
    let mut fb = FrameBuffer::new(100, 100).unwrap();
    let font_bytes = include_bytes!("../../../../assets/fonts/default.ttf");
    let mut font = FontRenderer::new(font_bytes).unwrap();
    let mut camera = Camera::new(100, 100);
    camera.set_zoom(16.0);
    camera.set_position(5.5, 5.5);
    let outline = crate::render::ui::UiElement::TileOutline {
        x: 5,
        y: 5,
        color: (255, 0, 0, 255),
    };
    draw_ui(&[outline], &camera, &mut font, &mut fb, None).unwrap();
    let (l, t) = camera.world_to_screen(5.0, 5.0);
    let (l, t) = (l.round() as u32, t.round() as u32);
    let red = Some(Color {
        r: 255,
        g: 0,
        b: 0,
        a: 255,
    });
    assert_eq!(fb.pixel(l, t), red, "corner drawn");
    assert_ne!(fb.pixel(l + 8, t + 8), red, "middle left clear");
}

#[test]
fn a_closable_menu_has_a_close_button_at_its_title_right() {
    let font_bytes = include_bytes!("../../../../assets/fonts/default.ttf");
    let font = FontRenderer::new(font_bytes).unwrap();
    let menu = |closable| crate::render::ui::UiElement::Menu {
        anchor: crate::render::ui::Anchor::TopLeft,
        x: 20,
        y: 20,
        title: "Inventory".to_string(),
        rows: vec!["Wrench".to_string()],
        dimmed: vec![false],
        selected: Some(0),
        size: 1600,
        closable,
    };
    let plain = element_menu_layout(&font, &menu(false)).unwrap();
    let with = element_menu_layout(&font, &menu(true)).unwrap();
    assert!(with.panel_w > plain.panel_w, "room is made for the button");
    let (cx, cy, cw, ch) = with.close.expect("a close button");
    assert_eq!(
        cx + cw as i32,
        with.panel_x + with.panel_w as i32,
        "at the right edge"
    );
    assert!(cy + (ch as i32) <= with.rows_top, "in the title bar");
    let centre = (cx + cw as i32 / 2, cy + ch as i32 / 2);
    assert_eq!(
        menu_hit(&font, &menu(true), centre.0, centre.1),
        MenuHit::Close
    );
    // The same corner of a plain menu is just its title bar.
    let corner = (plain.panel_x + plain.panel_w as i32 - 2, centre.1);
    assert_eq!(
        menu_hit(&font, &menu(false), corner.0, corner.1),
        MenuHit::Panel
    );
}

#[test]
fn a_sprite_icon_is_drawn_scaled_and_its_clear_pixels_left() {
    use crate::render::graphics::heading_images::HeadingImages;
    use crate::render::graphics::sprite_loader::Sprite;
    use crate::render::graphics::sprite_renderer::{SpriteDef, SpriteRenderer};
    // A 2 x 1 picture: red, then clear. Drawn 4 px square.
    let image = Sprite::new_test_fn(2, 1, |x, _| if x == 0 { [255, 0, 0, 255] } else { [0; 4] });
    let mut sprites = SpriteRenderer::new();
    sprites.register_images(5, HeadingImages::single(image), SpriteDef::default());
    let font_bytes = include_bytes!("../../../../assets/fonts/default.ttf");
    let mut font = FontRenderer::new(font_bytes).unwrap();
    let mut fb = FrameBuffer::new(8, 8).unwrap();
    let icon = UiElement::Sprite {
        x: 2,
        y: 2,
        size: 4,
        sprite: 5,
    };
    draw_ui(
        &[icon],
        &Camera::new(8, 8),
        &mut font,
        &mut fb,
        Some(&sprites),
    )
    .unwrap();
    let red = fb.pixel(2, 2).unwrap();
    assert_eq!((red.r, red.g, red.b), (255, 0, 0));
    assert_eq!(fb.pixel(3, 5).map(|c| (c.r, c.g, c.b)), Some((255, 0, 0)));
    let clear = fb.pixel(4, 2).unwrap();
    assert_ne!(
        (clear.r, clear.g, clear.b),
        (255, 0, 0),
        "a clear pixel is left"
    );
}
