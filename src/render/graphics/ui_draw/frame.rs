//! Drawing a [`UiElement::Frame`](crate::render::ui::UiElement::Frame) (a
//! box with cut corners, a line round it and perhaps a shadow) and a
//! [`Label`](crate::render::ui::UiElement::Label) (a line of text fitted to
//! its box). A frame is one [`Shape`]: one quad.

use crate::render::graphics::canvas::Canvas;
use crate::render::graphics::font_renderer::FontRenderer;
use crate::render::graphics::framebuffer::Color;
use crate::render::graphics_errors::GraphicsError;
use crate::render::ui::shape::Shape;
use crate::render::ui::theme::{self, Rgba};
use crate::render::ui::widgets::Rich;
use crate::render::ui::{Align, Rect};

/// How far a window glows, and what is on, in pixels.
const WINDOW_GLOW: u8 = 6;
const LIT_GLOW: u8 = 5;

/// The shape of a frame. What is on, or wants seeing to, glows a little.
fn frame(rect: Rect, (fill, edge): (Rgba, Rgba), cut: u32, raised: bool) -> Shape {
    let least = rect.w.min(rect.h);
    let cuts = if cut * 2 >= least {
        // A dot: eight sides.
        [(least * 3 / 10) as u8; 4]
    } else {
        [cut as u8, 0, cut as u8, 0]
    };
    // A line of the fill's own colour is none.
    let line = if edge == fill { (0, 0, 0, 0) } else { edge };
    let shape = Shape::plate(rect, cuts, line, fill);
    let lit = [theme::ACCENT_EDGE, theme::DANGER_EDGE, theme::CAUTION_EDGE];
    match (raised, lit.contains(&line)) {
        (true, _) => shape.raised().glow(WINDOW_GLOW),
        (_, true) => shape.glow(LIT_GLOW),
        _ => shape,
    }
}

/// Draw a frame.
pub(super) fn draw_frame<C: Canvas + ?Sized>(
    fb: &mut C,
    rect: Rect,
    colors: (Rgba, Rgba),
    cut: u32,
    raised: bool,
) {
    if rect.w > 0 && rect.h > 0 {
        fb.draw_shape(&frame(rect, colors, cut, raised));
    }
}

/// `text`, or as much of it as fits in `w` pixels and "…".
fn shorten<'a>(font: &FontRenderer, text: &'a str, size: f32, w: u32) -> std::borrow::Cow<'a, str> {
    if font.measure_text(text, size).0 <= w {
        return text.into();
    }
    let room = w.saturating_sub(font.measure_text("…", size).0);
    let end = font.fitting(text, size, room);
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
    let text = shorten(font, rich, size, rect.w);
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
