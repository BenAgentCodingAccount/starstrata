//! Unit tests for drawing the UI screens.

use super::*;
use crate::render::graphics::camera::Camera;
use crate::render::graphics::font_renderer::FontRenderer;
use crate::render::graphics::framebuffer::{Color, FrameBuffer};
use crate::render::ui::{Align, Face, MenuLook};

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

/// A menu of `rows` with its corner at (10, 10).
fn menu_of(rows: &[&str], look: MenuLook, closable: bool) -> UiElement {
    UiElement::Menu {
        anchor: crate::render::ui::Anchor::TopLeft,
        x: 10,
        y: 10,
        title: "Test Menu".to_string(),
        rows: rows.iter().map(|r| (*r).into()).collect(),
        dimmed: vec![false; rows.len()],
        selected: Some(1),
        size: 1600,
        closable,
        look,
        hint: String::new(),
    }
}

fn font() -> FontRenderer {
    FontRenderer::new(include_bytes!("../../../../assets/fonts/default.ttf")).unwrap()
}

#[test]
fn draw_menu_highlights_selected_row() {
    let win = (400, 300);
    let mut fb = FrameBuffer::new(win.0, win.1).unwrap();
    let mut font = font();
    let menu = menu_of(&["Row 1", "Row 2", "Row 3"], MenuLook::List, false);
    let layout = element_menu_layout(&font, &menu, win).unwrap();
    draw_ui(&[menu], &Camera::new(400, 300), &mut font, &mut fb, None).unwrap();
    // Near its right end, clear of the words.
    let at = |i: usize| {
        let r = layout.rows[i].1;
        fb.pixel(r.right() as u32 - 10, r.centre().1 as u32)
            .unwrap()
    };
    let of = |c: theme::Rgba| Color::from(c);
    assert_eq!(at(1), of(theme::ACCENT), "orange");
    let back = of(theme::WINDOW);
    assert!(at(0) == back && at(2) == back, "only that one");
}

#[test]
fn a_menu_too_long_for_the_window_turns_pages() {
    let font = font();
    let names: Vec<String> = (0..60).map(|i| format!("Row {i}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let win = (400, 300);
    let menu = menu_of(&names, MenuLook::List, true);
    let layout = element_menu_layout(&font, &menu, win).unwrap();
    let whole = layout.panel.y >= 0 && layout.panel.bottom() <= win.1 as i32;
    assert!(whole, "{:?}", layout.panel);
    let pager = layout.pager.expect("pages");
    assert_eq!((pager.page, layout.rows[0].0), (0, 0));
    let hit = |r: Rect| menu_hit(&font, &menu, win, r.centre());
    assert_eq!(hit(pager.on), MenuHit::Page(pager.per_page));
    let last = (pager.pages - 1) * pager.per_page;
    assert_eq!(hit(pager.back), MenuHit::Page(last), "round to the last");
    for (i, r) in &layout.rows {
        assert_eq!(hit(*r), MenuHit::Row(*i));
        assert!(r.bottom() <= pager.on.y);
    }
}

#[test]
fn a_frame_has_two_corners_cut_and_an_edge() {
    let mut fb = FrameBuffer::new(40, 40).unwrap();
    let blank = fb.pixel(0, 0);
    let (fill, edge) = ((10, 20, 200, 255), (250, 10, 10, 255));
    let frame = UiElement::Frame {
        rect: Rect::new(5, 5, 30, 30),
        fill,
        edge,
        cut: 8,
        raised: false,
    };
    draw_ui(&[frame], &Camera::new(40, 40), &mut font(), &mut fb, None).unwrap();
    for corner in [(5, 5), (34, 34)] {
        assert_eq!(fb.pixel(corner.0, corner.1), blank, "cut at {corner:?}");
    }
    for middle in [(20, 5), (5, 20), (34, 20), (20, 34), (34, 5), (5, 34)] {
        let at = fb.pixel(middle.0, middle.1);
        assert_eq!(at, Some(Color::from(edge)), "{middle:?}");
    }
    // Its fill is a little lighter towards the top.
    for y in [6, 20] {
        let c = fb.pixel(20, y).unwrap();
        assert!(c.r < 20 && c.b > 190, "filled under a 1 px line: {c:?}");
    }
}

#[test]
fn a_label_is_cut_to_its_box() {
    let mut fb = FrameBuffer::new(200, 30).unwrap();
    let blank = fb.pixel(0, 0);
    let label = |align| UiElement::Label {
        rect: Rect::new(50, 0, 60, 30),
        align,
        face: Face::Words,
        size: 1600,
        color: (255, 255, 255, 255),
        text: "Far too long for that box".into(),
    };
    for align in [Align::Left, Align::Centre, Align::Right] {
        let element = [label(align)];
        draw_ui(&element, &Camera::new(200, 30), &mut font(), &mut fb, None).unwrap();
    }
    let inked = |x: u32| (0..30).any(|y| fb.pixel(x, y) != blank);
    assert!((50..110).any(inked));
    assert!(!(0..49).chain(111..200).any(inked));
}

#[test]
fn marked_words_are_drawn_in_their_colour_and_the_rest_in_the_labels() {
    use crate::render::ui::widgets::{label, Ink, Rich};
    let mut fb = FrameBuffer::new(240, 30).unwrap();
    let words = Rich::from("lllll ").ink(Ink::Bad, "lllll");
    let element = [label(
        Rect::new(0, 0, 240, 30),
        Align::Left,
        1600,
        (255, 255, 255, 255),
        words,
    )];
    draw_ui(&element, &Camera::new(240, 30), &mut font(), &mut fb, None).unwrap();
    let (mut plain, mut marked) = (Vec::new(), Vec::new());
    for (x, y) in (0..240).flat_map(|x| (0..30).map(move |y| (x, y))) {
        let p = fb.pixel(x, y).unwrap();
        // White has as much blue as red; what is marked has less.
        match (p.r > 100, p.r > p.b.saturating_add(60)) {
            (true, false) => plain.push(x),
            (true, true) => marked.push(x),
            _ => {}
        }
    }
    assert!(!plain.is_empty() && !marked.is_empty());
    assert!(plain.iter().max() < marked.iter().min());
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
        rows: crate::render::ui::widgets::plain_lines(rows.clone()),
        dimmed: vec![false; rows.len()],
        selected: Some(0),
        size: 1800, // 18.0 * 100
        closable: false,
        look: Default::default(),
        hint: String::new(),
    };

    let layout = element_menu_layout(&font, &menu, (800, 600)).unwrap();
    draw_ui(&[menu], &Camera::new(200, 100), &mut font, &mut fb, None).unwrap();

    // Near-white pixels in each row's box.
    for (i, r) in layout.rows {
        let ink = (r.y..r.bottom())
            .flat_map(|y| (r.x..r.right()).map(move |x| (x as u32, y as u32)))
            .filter_map(|(x, y)| fb.pixel(x, y))
            .any(|p| p.r > 200 && p.g > 200 && p.b > 200);
        assert!(ink, "row {i}'s text not visible in centered menu");
    }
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
        rows: crate::render::ui::widgets::plain_lines(rows.clone()),
        dimmed: vec![false; rows.len()],
        selected: None,
        size: 1800, // 18.0 * 100
        closable: false,
        look: Default::default(),
        hint: String::new(),
    };

    draw_ui(&[menu], &Camera::new(400, 200), &mut font, &mut fb, None).unwrap();

    // Find the divider row by looking for DIVIDER_COLOR pixels
    let divider_color = Color::from(theme::EDGE);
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
        look: Default::default(),
        hint: String::new(),
    };
    draw_ui(&[menu], &Camera::new(400, 200), &mut font, &mut fb, None).unwrap();

    let d = Color::from(theme::EDGE);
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
        rows: crate::render::ui::widgets::plain_lines(rows.clone()),
        dimmed: vec![false; 2],
        selected: Some(0),
        size: 1600,
        closable: false,
        look: Default::default(),
        hint: String::new(),
    };
    let win = (400, 300);
    let layout = element_menu_layout(&font, &menu, win).unwrap();
    let hit = |at| menu_hit(&font, &menu, win, at);
    assert_eq!(hit(layout.rows[0].1.centre()), MenuHit::Row(0));
    assert_eq!(hit(layout.rows[1].1.centre()), MenuHit::Row(1));
    let mid_x = layout.panel.centre().0;
    assert_eq!(hit((mid_x, layout.panel.y + 2)), MenuHit::Panel);
    assert_eq!(hit((5, 5)), MenuHit::Outside);
    assert!(layout.close.is_none(), "no close button unless closable");
    // The draw fills exactly the laid-out panel (and its shadow's edge).
    let mut fb = FrameBuffer::new(win.0, win.1).unwrap();
    let blank = fb.pixel(0, 0);
    let mut font = font;
    draw_ui(&[menu], &Camera::new(400, 300), &mut font, &mut fb, None).unwrap();
    let row = layout.panel.centre().1 as u32;
    assert_ne!(fb.pixel(layout.panel.x as u32, row), blank);
    let past = layout.panel.right() as u32 + 10;
    assert_eq!(fb.pixel(past, row), blank);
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
        rows: vec!["Wrench".into()],
        dimmed: vec![false],
        selected: Some(0),
        size: 1600,
        closable,
        look: Default::default(),
        hint: String::new(),
    };
    let win = (800, 600);
    let layout = |closable| element_menu_layout(&font, &menu(closable), win).unwrap();
    let (plain, with) = (layout(false), layout(true));
    assert!(with.panel.w > plain.panel.w, "room is made for the button");
    let close = with.close.expect("a close button");
    assert!(with.panel.right() - close.right() < 12, "at the right edge");
    assert!(close.bottom() <= with.rows[0].1.y, "in the title bar");
    let hit = |closable, at| menu_hit(&font, &menu(closable), win, at);
    assert_eq!(hit(true, close.centre()), MenuHit::Close);
    // The same corner of a plain menu is just its title bar.
    let corner = (plain.panel.right() - 12, close.centre().1);
    assert_eq!(hit(false, corner), MenuHit::Panel);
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
        tint: None,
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
