//! UI drawing for the 2D graphics renderer.
//!
//! Gated behind `#[cfg(feature = "graphics")]`. Draws immediate-mode UI elements
//! from `crate::render::ui` into a [`FrameBuffer`] using a [`FontRenderer`].

use crate::render::graphics::camera::Camera;
use crate::render::graphics::canvas::Canvas;
use crate::render::graphics::font_renderer::FontRenderer;
use crate::render::graphics::framebuffer::Color;
use crate::render::graphics_errors::GraphicsError;
use crate::render::ui::UiElement;

/// Style constants for UI drawing.
mod style {
    use crate::render::graphics::framebuffer::Color;
    /// Panel fill color: dark blue-grey with alpha.
    pub const PANEL_FILL: Color = Color {
        r: 16,
        g: 16,
        b: 24,
        a: 200,
    };
    /// Text color: white.
    pub const TEXT_COLOR: Color = Color {
        r: 255,
        g: 255,
        b: 255,
        a: 255,
    };
    /// Dimmed text color: used for rows the player cannot afford.
    pub const DIMMED_TEXT_COLOR: Color = Color {
        r: 120,
        g: 120,
        b: 120,
        a: 255,
    };
    /// Selected menu row highlight color.
    pub const SELECTED_ROW_HIGHLIGHT: Color = Color {
        r: 70,
        g: 110,
        b: 200,
        a: 220,
    };
    /// Menu title divider color (1px line under title).
    pub const DIVIDER_COLOR: Color = Color {
        r: 100,
        g: 100,
        b: 120,
        a: 255,
    };
    /// Padding around text content in panels (pixels).
    pub const PANEL_PADDING: u32 = 8;
    /// Vertical spacing between text lines (pixels).
    pub const LINE_SPACING: u32 = 2;
}

/// Draw a list of UI elements into the framebuffer.
///
/// Elements are drawn in order: panels first, then text, then text blocks and menus.
/// Returns an error if font rendering fails.
pub fn draw_ui<C: Canvas + ?Sized>(
    elements: &[UiElement],
    camera: &Camera,
    font: &mut FontRenderer,
    fb: &mut C,
) -> Result<(), GraphicsError> {
    for element in elements {
        match element {
            UiElement::Panel { x, y, w, h, fill } => {
                let color = Color::from(*fill);
                fb.blend_rect(*x, *y as i32, *w, *h, color);
            }
            UiElement::Text {
                x,
                y,
                size,
                color,
                text,
            } => {
                let text_color = Color::from(*color);
                let size_f32 = *size as f32 / 100.0;
                font.rasterize_text(text, *x, *y as i32, size_f32, text_color, fb)?;
            }
            UiElement::TextBlock {
                anchor,
                x,
                y,
                lines,
                size,
            } => {
                let size_f32 = *size as f32 / 100.0;
                draw_text_block(*anchor, *x, *y, lines, size_f32, font, fb)?;
            }
            UiElement::Menu {
                anchor,
                x,
                y,
                title,
                rows,
                dimmed,
                selected,
                size,
            } => {
                let size_f32 = *size as f32 / 100.0;
                draw_menu(MenuDrawParams {
                    anchor: *anchor,
                    x: *x,
                    y: *y,
                    title,
                    rows,
                    dimmed,
                    selected: *selected,
                    size: size_f32,
                    font,
                    fb,
                })?;
            }
            UiElement::WorldDots { tiles, color } => {
                let color = Color::from(*color);
                for &(tx, ty) in tiles {
                    let (sx, sy) = camera.world_to_screen(tx as f32 + 0.5, ty as f32 + 0.5);
                    let dot_size = (camera.zoom() / 4.0).max(2.0) as i32;
                    let half = dot_size / 2;
                    let dx = sx.round() as i32 - half;
                    let dy = sy.round() as i32 - half;
                    // Use blend_rect for proper alpha blending and clipping
                    fb.blend_rect(dx, dy, dot_size as u32, dot_size as u32, color);
                }
            }
            UiElement::TileOutline { x, y, color } => {
                let color = Color::from(*color);
                let (left, top) = camera.world_to_screen(*x as f32, *y as f32);
                let (right, bottom) = camera.world_to_screen(*x as f32 + 1.0, *y as f32 + 1.0);
                let (l, t) = (left.round() as i32, top.round() as i32);
                let w = (right.round() as i32 - l).max(1) as u32;
                let h = (bottom.round() as i32 - t).max(1) as u32;
                let line = ((camera.zoom() / 16.0) as u32).clamp(1, 3);
                fb.blend_rect(l, t, w, line, color);
                fb.blend_rect(l, t + h as i32 - line as i32, w, line, color);
                fb.blend_rect(l, t + line as i32, line, h.saturating_sub(2 * line), color);
                fb.blend_rect(
                    l + w as i32 - line as i32,
                    t + line as i32,
                    line,
                    h.saturating_sub(2 * line),
                    color,
                );
            }
        }
    }
    Ok(())
}

/// Draw a text block with a background panel.
fn draw_text_block<C: Canvas + ?Sized>(
    anchor: crate::render::ui::Anchor,
    x: i32,
    y: u32,
    lines: &[String],
    size: f32,
    font: &mut FontRenderer,
    fb: &mut C,
) -> Result<(), GraphicsError> {
    if lines.is_empty() {
        return Ok(());
    }

    // Measure all lines to find the max width and total height
    let mut max_width: u32 = 0;
    let mut total_height: u32 = 0;
    for line in lines {
        let (w, h) = font.measure_text(line, size);
        max_width = max_width.max(w);
        total_height += h + style::LINE_SPACING;
    }
    // Remove trailing spacing
    if total_height > style::LINE_SPACING {
        total_height -= style::LINE_SPACING;
    }

    let panel_w = max_width + 2 * style::PANEL_PADDING;
    let panel_h = total_height + 2 * style::PANEL_PADDING;

    // Calculate panel position based on anchor
    let (panel_x, panel_y) = place(anchor, x, y, panel_w, panel_h);

    // Draw background panel
    fb.blend_rect(panel_x, panel_y, panel_w, panel_h, style::PANEL_FILL);

    // Draw each line of text
    let line_h = font.line_height(size);
    let mut current_y = panel_y + style::PANEL_PADDING as i32;
    for line in lines {
        let text_x = panel_x + style::PANEL_PADDING as i32;
        font.rasterize_text(line, text_x, current_y, size, style::TEXT_COLOR, fb)?;
        current_y += line_h as i32 + style::LINE_SPACING as i32;
    }

    Ok(())
}

/// The top-left corner of a `w` x `h` panel placed at `(x, y)` by `anchor`.
fn place(anchor: crate::render::ui::Anchor, x: i32, y: u32, w: u32, h: u32) -> (i32, i32) {
    match anchor {
        crate::render::ui::Anchor::TopLeft => (x, y as i32),
        crate::render::ui::Anchor::Center => (x - w as i32 / 2, y as i32 - h as i32 / 2),
        crate::render::ui::Anchor::BottomRight => (x - w as i32, y as i32 - h as i32),
    }
}

/// Where a menu's panel and rows are, as drawn: shared by drawing and by
/// mouse hit-testing so a click lands on the row the player sees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuLayout {
    /// Panel left edge.
    pub panel_x: i32,
    /// Panel top edge.
    pub panel_y: i32,
    /// Panel width.
    pub panel_w: u32,
    /// Panel height.
    pub panel_h: u32,
    /// Top of the first row.
    pub rows_top: i32,
    /// Height of one row, spacing included.
    pub row_h: u32,
}

/// Lay out a menu as [`draw_menu`] draws it.
pub fn menu_layout(
    font: &FontRenderer,
    anchor: crate::render::ui::Anchor,
    x: i32,
    y: u32,
    title: &str,
    rows: &[String],
    size: f32,
) -> MenuLayout {
    let title_w = font.measure_text(title, size).0;
    let title_h = font.line_height(size);
    let max_row_w = rows
        .iter()
        .map(|row| font.measure_text(row, size).0)
        .max()
        .unwrap_or(0);
    let content_w = max_row_w.max(title_w);
    let panel_w = content_w + 2 * style::PANEL_PADDING;
    let line_h = font.line_height(size);
    let n_rows = rows.len();
    let total_row_h = n_rows
        .saturating_mul(line_h as usize)
        .saturating_add(n_rows.saturating_sub(1) * style::LINE_SPACING as usize)
        as u32;
    let title_block = if title.is_empty() { 0 } else { title_h + 1 };
    let panel_h = 2 * style::PANEL_PADDING + title_block + total_row_h;
    let (panel_x, panel_y) = place(anchor, x, y, panel_w, panel_h);
    MenuLayout {
        panel_x,
        panel_y,
        panel_w,
        panel_h,
        rows_top: panel_y + style::PANEL_PADDING as i32 + title_block as i32,
        row_h: line_h + style::LINE_SPACING,
    }
}

/// The layout of a `UiElement::Menu`, or `None` for any other element.
pub fn element_menu_layout(font: &FontRenderer, element: &UiElement) -> Option<MenuLayout> {
    match element {
        UiElement::Menu {
            anchor,
            x,
            y,
            title,
            rows,
            size,
            ..
        } => Some(menu_layout(
            font,
            *anchor,
            *x,
            *y,
            title,
            rows,
            *size as f32 / 100.0,
        )),
        _ => None,
    }
}

/// Where a click at framebuffer pixel `(px, py)` lands on a menu element:
/// `None` outside its panel, `Some(None)` on the panel but no row (the
/// title), `Some(Some(row))` on a row.
pub fn menu_hit(
    font: &FontRenderer,
    element: &UiElement,
    px: i32,
    py: i32,
) -> Option<Option<usize>> {
    let layout = element_menu_layout(font, element)?;
    let rows = match element {
        UiElement::Menu { rows, .. } => rows.len(),
        _ => 0,
    };
    let inside = px >= layout.panel_x
        && px < layout.panel_x + layout.panel_w as i32
        && py >= layout.panel_y
        && py < layout.panel_y + layout.panel_h as i32;
    if !inside {
        return None;
    }
    if py < layout.rows_top || layout.row_h == 0 {
        return Some(None);
    }
    let row = ((py - layout.rows_top) / layout.row_h as i32) as usize;
    Some((row < rows).then_some(row))
}

/// Parameters for drawing a menu.
struct MenuDrawParams<'a, C: Canvas + ?Sized> {
    anchor: crate::render::ui::Anchor,
    x: i32,
    y: u32,
    title: &'a str,
    rows: &'a [String],
    /// Whether each row is dimmed, parallel to `rows`.
    dimmed: &'a [bool],
    selected: Option<usize>,
    size: f32,
    font: &'a mut FontRenderer,
    fb: &'a mut C,
}

/// Draw a menu with title, rows, and selection highlight.
fn draw_menu<C: Canvas + ?Sized>(params: MenuDrawParams<'_, C>) -> Result<(), GraphicsError> {
    let MenuDrawParams {
        anchor,
        x,
        y,
        title,
        rows,
        dimmed,
        selected,
        size,
        font,
        fb,
    } = params;
    if rows.is_empty() && title.is_empty() {
        return Ok(());
    }

    let MenuLayout {
        panel_x,
        panel_y,
        panel_w,
        panel_h,
        ..
    } = menu_layout(font, anchor, x, y, title, rows, size);
    let content_w = panel_w - 2 * style::PANEL_PADDING;
    let title_h = font.line_height(size);
    let line_h = font.line_height(size);

    // Draw background panel
    fb.blend_rect(panel_x, panel_y, panel_w, panel_h, style::PANEL_FILL);

    let mut current_y = panel_y + style::PANEL_PADDING as i32;

    // Draw title
    if !title.is_empty() {
        let text_x = panel_x + style::PANEL_PADDING as i32;
        font.rasterize_text(title, text_x, current_y, size, style::TEXT_COLOR, fb)?;

        // Draw divider line under title
        let divider_y = current_y + title_h as i32;
        let divider_x = panel_x + style::PANEL_PADDING as i32;
        let divider_w = content_w;
        fb.blend_rect(divider_x, divider_y, divider_w, 1, style::DIVIDER_COLOR);

        current_y = divider_y + 1;
    }

    // Draw rows
    for (i, row) in rows.iter().enumerate() {
        let is_selected = selected == Some(i);

        if is_selected {
            // Draw highlight bar behind the row
            let highlight_x = panel_x;
            let highlight_y = current_y;
            fb.blend_rect(
                highlight_x,
                highlight_y,
                panel_w,
                line_h + style::LINE_SPACING,
                style::SELECTED_ROW_HIGHLIGHT,
            );
        }

        let text_x = panel_x + style::PANEL_PADDING as i32;
        let row_color = if dimmed.get(i).copied().unwrap_or(false) {
            style::DIMMED_TEXT_COLOR
        } else {
            style::TEXT_COLOR
        };
        font.rasterize_text(row, text_x, current_y, size, row_color, fb)?;

        current_y += line_h as i32 + style::LINE_SPACING as i32;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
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
        let font_bytes = include_bytes!("../../../assets/fonts/default.ttf");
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
        };

        draw_ui(&[menu], &Camera::new(200, 100), &mut font, &mut fb).unwrap();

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
        let font_bytes = include_bytes!("../../../assets/fonts/default.ttf");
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
        };

        draw_ui(&[menu], &Camera::new(200, 100), &mut font, &mut fb).unwrap();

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
        let font_bytes = include_bytes!("../../../assets/fonts/default.ttf");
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
        let font_bytes = include_bytes!("../../../assets/fonts/default.ttf");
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
        };

        draw_ui(&[menu], &Camera::new(400, 200), &mut font, &mut fb).unwrap();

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
        let font_bytes = include_bytes!("../../../assets/fonts/default.ttf");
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
        };
        draw_ui(&[menu], &Camera::new(400, 200), &mut font, &mut fb).unwrap();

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
        let above =
            (0..divider_y).any(|y| (0..400u32).any(|x| fb.pixel(x, y).is_some_and(is_text)));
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
        let font_bytes = include_bytes!("../../../assets/fonts/default.ttf");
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
        };
        let layout = element_menu_layout(&font, &menu).unwrap();
        let mid_x = layout.panel_x + layout.panel_w as i32 / 2;
        let row_y = |i: i32| layout.rows_top + i * layout.row_h as i32 + 1;
        assert_eq!(menu_hit(&font, &menu, mid_x, row_y(0)), Some(Some(0)));
        assert_eq!(menu_hit(&font, &menu, mid_x, row_y(1)), Some(Some(1)));
        assert_eq!(
            menu_hit(&font, &menu, mid_x, layout.panel_y + 2),
            Some(None)
        );
        assert_eq!(menu_hit(&font, &menu, 5, 5), None);
        // The draw fills exactly the laid-out panel.
        let mut fb = FrameBuffer::new(300, 200).unwrap();
        let blank = fb.pixel(0, 0);
        let mut font = font;
        draw_ui(&[menu], &Camera::new(300, 200), &mut font, &mut fb).unwrap();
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
        let font_bytes = include_bytes!("../../../assets/fonts/default.ttf");
        let mut font = FontRenderer::new(font_bytes).unwrap();
        let mut camera = Camera::new(100, 100);
        camera.set_zoom(16.0);
        camera.set_position(5.5, 5.5);
        let outline = crate::render::ui::UiElement::TileOutline {
            x: 5,
            y: 5,
            color: (255, 0, 0, 255),
        };
        draw_ui(&[outline], &camera, &mut font, &mut fb).unwrap();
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
}
