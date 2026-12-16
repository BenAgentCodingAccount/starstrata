//! UI drawing for the 2D graphics renderer.
//!
//! Gated behind `#[cfg(feature = "graphics")]`. Draws immediate-mode UI elements
//! from `crate::render::ui` into a [`FrameBuffer`] using a [`FontRenderer`].

use crate::render::graphics::camera::Camera;
use crate::render::graphics::canvas::Canvas;
use crate::render::graphics::font_renderer::FontRenderer;
use crate::render::graphics::framebuffer::Color;
use crate::render::graphics::sprite_renderer::SpriteRenderer;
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
/// Sprite icons take their pictures from `sprites` (none drawn without).
/// Returns an error if font rendering fails.
pub fn draw_ui<C: Canvas + ?Sized>(
    elements: &[UiElement],
    camera: &Camera,
    font: &mut FontRenderer,
    fb: &mut C,
    sprites: Option<&SpriteRenderer>,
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
                closable,
            } => {
                let size_f32 = *size as f32 / 100.0;
                draw_menu(MenuDrawParams {
                    closable: *closable,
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
            UiElement::Sprite { x, y, size, sprite } => {
                let image = sprites
                    .and_then(|s| s.images(*sprite))
                    .map(|(images, _)| images.south());
                fb.draw_sprite(*sprite, image, *x, *y, *size);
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
                // Opposite corners: with the view turned a quarter turn
                // they may land in any order.
                let (ax, ay) = camera.world_to_screen(*x as f32, *y as f32);
                let (bx, by) = camera.world_to_screen(*x as f32 + 1.0, *y as f32 + 1.0);
                let (left, right) = (ax.min(bx), ax.max(bx));
                let (top, bottom) = (ay.min(by), ay.max(by));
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
    /// The close button's box `(x, y, w, h)`, when the menu has one.
    pub close: Option<(i32, i32, u32, u32)>,
}

/// The close button's label.
const CLOSE_LABEL: &str = "x";

/// Where a pointer at a framebuffer pixel lands on a menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuHit {
    /// Off the menu's panel.
    Outside,
    /// On the panel but on no row (the title, padding or below the rows).
    Panel,
    /// On the close button.
    Close,
    /// On row `n`.
    Row(usize),
}

/// What a menu's layout depends on: where it is anchored and what it says.
#[derive(Debug, Clone, Copy)]
pub struct MenuShape<'a> {
    pub anchor: crate::render::ui::Anchor,
    pub x: i32,
    pub y: u32,
    pub title: &'a str,
    pub rows: &'a [String],
    pub size: f32,
    pub closable: bool,
}

/// Lay out a menu as [`draw_menu`] draws it.
pub fn menu_layout(font: &FontRenderer, shape: MenuShape<'_>) -> MenuLayout {
    let MenuShape {
        anchor,
        x,
        y,
        title,
        rows,
        size,
        closable,
    } = shape;
    // A close button sits at the title's right, a gap away.
    let close_w = if closable {
        font.measure_text(CLOSE_LABEL, size).0 + 2 * style::PANEL_PADDING
    } else {
        0
    };
    let title_w = font.measure_text(title, size).0 + close_w;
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
    // The button's box: the panel's top-right corner down to the divider.
    let close = closable.then(|| {
        (
            panel_x + panel_w as i32 - close_w as i32,
            panel_y,
            close_w,
            style::PANEL_PADDING + title_block,
        )
    });
    MenuLayout {
        panel_x,
        panel_y,
        panel_w,
        panel_h,
        rows_top: panel_y + style::PANEL_PADDING as i32 + title_block as i32,
        row_h: line_h + style::LINE_SPACING,
        close,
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
            closable,
            ..
        } => Some(menu_layout(
            font,
            MenuShape {
                anchor: *anchor,
                x: *x,
                y: *y,
                title,
                rows,
                size: *size as f32 / 100.0,
                closable: *closable,
            },
        )),
        _ => None,
    }
}

/// Where a pointer at framebuffer pixel `(px, py)` lands on a menu
/// element ([`MenuHit::Outside`] for any other element).
pub fn menu_hit(font: &FontRenderer, element: &UiElement, px: i32, py: i32) -> MenuHit {
    let Some(layout) = element_menu_layout(font, element) else {
        return MenuHit::Outside;
    };
    let rows = match element {
        UiElement::Menu { rows, .. } => rows.len(),
        _ => 0,
    };
    let inside = px >= layout.panel_x
        && px < layout.panel_x + layout.panel_w as i32
        && py >= layout.panel_y
        && py < layout.panel_y + layout.panel_h as i32;
    if !inside {
        return MenuHit::Outside;
    }
    if let Some((cx, cy, cw, ch)) = layout.close {
        if px >= cx && px < cx + cw as i32 && py >= cy && py < cy + ch as i32 {
            return MenuHit::Close;
        }
    }
    if py < layout.rows_top || layout.row_h == 0 {
        return MenuHit::Panel;
    }
    let row = ((py - layout.rows_top) / layout.row_h as i32) as usize;
    if row < rows {
        MenuHit::Row(row)
    } else {
        MenuHit::Panel
    }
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
    closable: bool,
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
        closable,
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
        close,
        ..
    } = menu_layout(
        font,
        MenuShape {
            anchor,
            x,
            y,
            title,
            rows,
            size,
            closable,
        },
    );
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
        if let Some((cx, _, _, _)) = close {
            let label_x = cx + style::PANEL_PADDING as i32;
            font.rasterize_text(CLOSE_LABEL, label_x, current_y, size, style::TEXT_COLOR, fb)?;
        }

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
mod tests;
