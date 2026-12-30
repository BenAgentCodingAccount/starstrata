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
use crate::render::snapshot::Cell;
use crate::render::ui::widgets::Rich;
use crate::render::ui::{theme, Face, Rect, UiElement};

mod frame;
mod menu;

pub use menu::{element_menu_layout, menu_hit, MenuHit, MenuLayout, Pager};

/// What only the drawing itself needs; the look of things is in
/// [`crate::render::ui::theme`].
mod style {
    /// Padding beside and over a text block's lines (pixels).
    pub const BLOCK_PAD: (u32, u32) = (12, 8);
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
            UiElement::Menu { .. } => menu::draw_menu(element, font, fb)?,
            UiElement::Frame {
                rect,
                fill,
                edge,
                cut,
                raised,
            } => {
                frame::draw_frame(fb, *rect, (*fill, *edge), *cut, *raised);
            }
            UiElement::Shape(shape) => fb.draw_shape(shape),
            UiElement::Label {
                rect,
                align,
                face,
                size,
                color,
                text,
            } => {
                let (size, color) = (*size as f32 / 100.0, Color::from(*color));
                frame::draw_label(fb, font, *rect, *align, (*face, size), color, text)?;
            }
            UiElement::Sprite {
                x,
                y,
                size,
                sprite,
                tint,
            } => {
                let image = sprites
                    .and_then(|s| s.images(*sprite))
                    .map(|(images, _)| images.south());
                let rect = Rect::new(*x, *y, *size as i32, *size as i32);
                let tint = tint.unwrap_or((255, 255, 255));
                fb.draw_picture(Cell::whole(*sprite), image, rect, tint);
            }
            UiElement::Picture { rect, cell, tint } => {
                let image = sprites
                    .and_then(|s| s.images(cell.sprite))
                    .map(|(images, _)| images.south());
                fb.draw_picture(*cell, image, *rect, *tint);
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
    lines: &[Rich],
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

    let (pad_x, pad_y) = style::BLOCK_PAD;
    let panel_w = max_width + 2 * pad_x;
    let panel_h = total_height + 2 * pad_y;

    // Calculate panel position based on anchor
    let (panel_x, panel_y) = place(anchor, x, y, panel_w, panel_h);

    // Draw background panel
    let panel = Rect::new(panel_x, panel_y, panel_w as i32, panel_h as i32);
    let colors = (theme::WINDOW, theme::EDGE);
    frame::draw_frame(fb, panel, colors, theme::CUT + 2, true);

    // Draw each line of text
    let line_h = font.line_height(size);
    let color = Color::from(theme::TEXT);
    let mut current_y = panel_y + pad_y as i32;
    for line in lines {
        let text_x = panel_x + pad_x as i32;
        let ink = |at| frame::ink(line, at, color);
        font.rasterize_inked(Face::Words, line, (text_x, current_y), size, ink, fb)?;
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

#[cfg(test)]
mod tests;
