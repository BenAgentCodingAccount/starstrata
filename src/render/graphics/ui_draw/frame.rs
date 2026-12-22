//! Drawing a [`UiElement::Frame`](crate::render::ui::UiElement::Frame) (a
//! box with round corners, a line round it and perhaps a soft shadow) and
//! a [`Label`](crate::render::ui::UiElement::Label) (a line of text fitted
//! to its box).
//!
//! A canvas has no curves. A round corner is a small coverage bitmap drawn
//! as a glyph is, so it is smooth, the same on both renderers and, on the
//! GPU, one quad.

use super::style;
use crate::render::graphics::canvas::Canvas;
use crate::render::graphics::font_renderer::FontRenderer;
use crate::render::graphics::framebuffer::Color;
use crate::render::graphics_errors::GraphicsError;
use crate::render::ui::widgets::Rich;
use crate::render::ui::{Align, Rect};

/// Marks a corner's key apart from every glyph's (a character and a size).
const CORNER_KEY: u64 = 1 << 63;
/// The most a corner is rounded, in pixels.
const MAX_RADIUS: u32 = 32;

/// The four corners: whether at the right, whether at the bottom.
const CORNERS: [(bool, bool); 4] = [(false, false), (true, false), (false, true), (true, true)];

/// How much of each pixel of a corner is inside a quarter circle of radius
/// `r` (times `alpha`), and with `ring` at most 1 px in from its edge.
fn corner_coverage(r: u32, ring: bool, (right, bottom): (bool, bool), alpha: u8) -> Vec<u8> {
    // Each pixel is asked at 4 x 4 points.
    const N: u32 = 4;
    let radius = (r * 2 * N) as i64;
    let inner = radius - i64::from(2 * N);
    let inside = |px: u32, py: u32| {
        // From the circle's middle, in eighths of a pixel, at the points'
        // middles.
        let (dx, dy) = (
            radius - i64::from(2 * px + 1),
            radius - i64::from(2 * py + 1),
        );
        let d = dx * dx + dy * dy;
        d <= radius * radius && !(ring && d <= inner * inner)
    };
    let mut out = Vec::with_capacity((r * r) as usize);
    for y in 0..r {
        for x in 0..r {
            let (x, y) = (
                if right { r - 1 - x } else { x },
                if bottom { r - 1 - y } else { y },
            );
            let points = (0..N * N).filter(|p| inside(x * N + p % N, y * N + p / N));
            out.push((points.count() as u32 * u32::from(alpha) / (N * N)) as u8);
        }
    }
    out
}

/// Draw the corners of `rect`, filled or only their `ring`.
fn corners<C: Canvas + ?Sized>(
    fb: &mut C,
    rect: Rect,
    r: u32,
    ring: bool,
    color: Color,
) -> Result<(), GraphicsError> {
    for (i, (right, bottom)) in CORNERS.into_iter().enumerate() {
        let x = if right {
            rect.right() - r as i32
        } else {
            rect.x
        };
        let y = if bottom {
            rect.bottom() - r as i32
        } else {
            rect.y
        };
        // The opacity is in the coverage: a glyph's colour is drawn solid.
        let key = CORNER_KEY
            | u64::from(color.a) << 16
            | u64::from(r) << 8
            | u64::from(ring) << 4
            | i as u64;
        let coverage = corner_coverage(r, ring, (right, bottom), color.a);
        let solid = Color { a: 255, ..color };
        fb.draw_glyph(key, x, y, r, r, &coverage, solid)?;
    }
    Ok(())
}

/// Fill `rect`, its corners rounded by `r` pixels.
fn fill<C: Canvas + ?Sized>(
    fb: &mut C,
    rect: Rect,
    r: u32,
    color: Color,
) -> Result<(), GraphicsError> {
    if color.a == 0 || rect.w == 0 || rect.h == 0 {
        return Ok(());
    }
    let r = r.min(rect.w / 2).min(rect.h / 2).min(MAX_RADIUS);
    let (side, x) = (r as i32, rect.x);
    fb.blend_rect(x + side, rect.y, rect.w - 2 * r, rect.h, color);
    if r > 0 {
        fb.blend_rect(x, rect.y + side, r, rect.h - 2 * r, color);
        fb.blend_rect(rect.right() - side, rect.y + side, r, rect.h - 2 * r, color);
        corners(fb, rect, r, false, color)?;
    }
    Ok(())
}

/// The 1 px line just inside `rect`'s edge.
fn ring<C: Canvas + ?Sized>(
    fb: &mut C,
    rect: Rect,
    r: u32,
    color: Color,
) -> Result<(), GraphicsError> {
    if color.a == 0 || rect.w < 2 || rect.h < 2 {
        return Ok(());
    }
    let r = r.min(rect.w / 2).min(rect.h / 2).min(MAX_RADIUS);
    let side = r as i32;
    let (across, down) = (rect.w - 2 * r, rect.h - 2 * r);
    fb.blend_rect(rect.x + side, rect.y, across, 1, color);
    fb.blend_rect(rect.x + side, rect.bottom() - 1, across, 1, color);
    // Square corners belong to the lines across.
    let (top, down) = if r == 0 { (1, down - 2) } else { (side, down) };
    fb.blend_rect(rect.x, rect.y + top, 1, down, color);
    fb.blend_rect(rect.right() - 1, rect.y + top, 1, down, color);
    if r > 0 {
        corners(fb, rect, r, true, color)?;
    }
    Ok(())
}

/// Draw a frame.
pub(super) fn draw_frame<C: Canvas + ?Sized>(
    fb: &mut C,
    rect: Rect,
    (fill_color, edge): (Color, Color),
    radius: u32,
    raised: bool,
) -> Result<(), GraphicsError> {
    if raised {
        // Wider and fainter each time, a little below.
        for grow in 1..=style::SHADOW_STEPS {
            let g = grow * 2;
            let around = Rect::new(
                rect.x - g,
                rect.y - g + 3,
                rect.w as i32 + 2 * g,
                rect.h as i32 + 2 * g,
            );
            fill(fb, around, radius + g as u32, style::SHADOW)?;
        }
    }
    if edge == fill_color {
        return fill(fb, rect, radius, fill_color);
    }
    fill(fb, rect.inset(1, 1), radius.saturating_sub(1), fill_color)?;
    ring(fb, rect, radius, edge)
}

/// `text`, or as much of it as fits in `w` pixels and "…".
fn cut<'a>(font: &FontRenderer, text: &'a str, size: f32, w: u32) -> std::borrow::Cow<'a, str> {
    if font.measure_text(text, size).0 <= w {
        return text.into();
    }
    let room = w.saturating_sub(font.measure_text("…", size).0);
    let mut end = 0;
    for (at, c) in text.char_indices() {
        let next = at + c.len_utf8();
        if font.measure_text(&text[..next], size).0 > room {
            break;
        }
        end = next;
    }
    format!("{}…", text[..end].trim_end()).into()
}

/// Draw a label.
pub(super) fn draw_label<C: Canvas + ?Sized>(
    fb: &mut C,
    font: &mut FontRenderer,
    rect: Rect,
    align: Align,
    size: f32,
    color: Color,
    rich: &Rich,
) -> Result<(), GraphicsError> {
    let text = cut(font, rich, size, rect.w);
    let (w, h) = font.measure_text(&text, size);
    let spare = rect.w as i32 - w as i32;
    let x = match align {
        Align::Left => rect.x,
        Align::Centre => rect.x + spare / 2,
        Align::Right => rect.x + spare,
    };
    // A line's box has more room under its letters than over them.
    let y = rect.y + (rect.h as i32 - h as i32 + 2) / 2;
    font.rasterize_inked(&text, (x, y), size, |at| ink(rich, at, color), fb)
}

/// The colour of the character at byte `at` of `rich`: `color` unless it is
/// part of something with its own.
pub(super) fn ink(rich: &Rich, at: usize, color: Color) -> Color {
    rich.ink_at(at).map_or(color, |i| Color::from(i.color()))
}
