//! Consoles: the displays of a ship's and a station's computers. Their
//! frames and buttons are flat, as every window's; only what they measure
//! (dials, the map, the helm's ring) glows and moves. The
//! parts they are made of are here ([`Deck`]); each console lays its own
//! out in its own file.
//!
//! What glows and moves is worked out by the graphics card ([`Shape`]), so
//! a console costs no more to show than a window.

pub mod helm;
pub mod machine;
mod mining;

use super::shape::{Kind, Shape};
use super::theme::{self, Rgba};
use super::widgets::{self, Rich};
use super::{Align, Dept, Rect, UiElement};

/// "12.3 l".
pub fn litres(ml: u64) -> String {
    format!("{}.{} l", ml / 1000, ml % 1000 / 100)
}

/// `color` at `alpha` of its opacity.
pub const fn see_through(color: Rgba, alpha: u8) -> Rgba {
    (color.0, color.1, color.2, alpha)
}

/// A console's window: a window as any other ([`widgets::titled_window`]),
/// with its `tag` in a box by the close button.
pub fn frame(r: Rect, title: &str, tag: &str, cursor: Option<(i32, i32)>) -> Vec<UiElement> {
    let mut out = widgets::titled_window(r, Dept::of_tag(tag), title, cursor);
    let close = widgets::close_button(r);
    let w = widgets::chip_width(tag) + 4;
    let at = Rect::new(close.x - 10 - w, close.y + 3, w, close.h as i32 - 6);
    out.extend(widgets::chip(at, theme::TEXT_DIM, tag));
    out
}

/// What covers a console in `r` as it comes on: drawn last.
pub fn open_over(r: Rect) -> Shape {
    Shape {
        second: see_through(theme::GLASS, 235),
        ..Shape::of(r, Kind::Boot, theme::HOLO_BRIGHT)
    }
}

/// How a console's button stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Ready,
    /// The thing to do now.
    Main,
    /// Switched on.
    On,
    Off,
}

/// Where a console is drawn. All sizes given are for a screen 720 pixels
/// high; where there is room they are a little larger, for its words to be as
/// large as other windows'.
#[derive(Debug, Clone, Default)]
pub struct Deck {
    percent: i32,
    cursor: Option<(i32, i32)>,
    out: Vec<UiElement>,
}

impl Deck {
    pub fn new((_, win_h): (u32, u32), cursor: Option<(i32, i32)>) -> Self {
        Self {
            percent: Self::percent(win_h),
            cursor,
            out: Vec::new(),
        }
    }

    /// How much larger than on a small screen everything is.
    fn percent(win_h: u32) -> i32 {
        (win_h as i32 * 100 / 720).clamp(100, 115)
    }

    /// `v` pixels of a small screen.
    pub fn px(&self, v: i32) -> i32 {
        v * self.percent / 100
    }

    pub fn done(self) -> Vec<UiElement> {
        self.out
    }

    pub fn extend(&mut self, more: Vec<UiElement>) {
        self.out.extend(more);
    }

    pub fn shape(&mut self, shape: Shape) {
        self.out.push(UiElement::Shape(shape));
    }

    /// Words along `rect`, `size` pixels high.
    pub fn text(
        &mut self,
        rect: Rect,
        align: Align,
        size: i32,
        color: Rgba,
        text: impl Into<Rich>,
    ) {
        // Whole pixels, and never too small to read.
        let size = (self.px(size) * 100).max(theme::SMALL as i32);
        self.out
            .push(widgets::label(rect, align, size as u32, color, text));
    }

    fn cut(&self, v: i32) -> u8 {
        self.px(v).clamp(0, 255) as u8
    }

    /// A pane of glass with `title` in its corner and `tag` at its right;
    /// what is left of it below them.
    pub fn pane(&mut self, r: Rect, title: &str, tag: &str) -> Rect {
        let cuts = [self.cut(14), 0, self.cut(14), 0];
        self.shape(Shape::plate(r, cuts, theme::WINDOW_EDGE, theme::GLASS));
        let tab = Rect::new(r.x + self.px(14), r.y, self.px(48), 3);
        let room = Dept::of_tag(tag).color();
        self.shape(Shape::fade(tab, false, room, room));
        let (pad, head) = (self.px(14), self.px(30));
        let line = Rect::new(r.x + pad, r.y + self.px(3), r.w as i32 - 2 * pad, head);
        self.text(line, Align::Left, 14, theme::HOLO_BRIGHT, title);
        self.out
            .push(widgets::mono(line, Align::Right, theme::HOLO_DIM, tag));
        let under = Rect::new(line.x, line.bottom(), line.w as i32, 1);
        self.shape(Shape::fade(under, true, theme::EDGE, theme::EDGE));
        let top = under.bottom() + self.px(8);
        Rect::new(line.x, top, line.w as i32, r.bottom() - pad - top)
    }

    /// `name` at the left of a line and `value` at its right.
    pub fn reading(&mut self, r: Rect, name: &str, value: &str, color: Rgba) {
        self.text(r, Align::Left, 12, theme::HOLO_DIM, name);
        self.text(r, Align::Right, 14, color, value);
    }

    /// A bar in pieces, `filled` thousandths of it lit.
    pub fn meter(&mut self, r: Rect, filled: u16, color: Rgba) {
        self.out.extend(widgets::meter(r, filled, color));
    }

    /// A button: what it does, a word on how that stands, and its key.
    pub fn key(&mut self, r: Rect, (name, note, key): (&str, &str, &str), look: Key) {
        let hovered = self.cursor.is_some_and(|(x, y)| r.contains(x, y));
        let (line, fill, words) = match look {
            Key::Main => (theme::HEAT, theme::HEAT_GLASS, theme::HEAT_BRIGHT),
            Key::On => (theme::ACCENT_LINE, theme::HEAT_GLASS, theme::HEAT_BRIGHT),
            Key::Ready => (theme::EDGE, theme::GLASS_LIT, theme::HOLO_BRIGHT),
            Key::Off => (theme::EDGE, theme::SURFACE_OFF, theme::HOLO_OFF),
        };
        let fill = match (hovered, look) {
            (true, Key::Main | Key::On) => theme::ACCENT_HOVER,
            (true, Key::Ready) => theme::SURFACE_HOVER,
            _ => fill,
        };
        let cut = theme::CUT as u8;
        let plate = Shape::plate(r, [cut, 0, cut, 0], line, fill);
        self.shape(plate.throbs(look == Key::Main).width(6));
        if matches!(look, Key::Main | Key::On) {
            self.out.push(widgets::on_bar(r, theme::CUT));
        }
        let inner = r.inset(self.px(14), self.px(5));
        let half = inner.h as i32 / 2;
        let upper = Rect::new(inner.x, inner.y, inner.w as i32, half);
        let lower = Rect::new(inner.x, inner.y + half, inner.w as i32, half);
        self.text(upper, Align::Left, 15, words, name);
        if !key.is_empty() {
            let (w, h) = (widgets::chip_width(key), 18);
            let at = Rect::new(r.right() - 6 - w, r.y + 6, w, h);
            let color = if look == Key::Off {
                theme::HOLO_OFF
            } else {
                theme::HOLO_DIM
            };
            self.out.extend(widgets::chip(at, color, key));
        }
        let noted = match look {
            Key::Off => theme::HOLO_OFF,
            _ => theme::HOLO_DIM,
        };
        self.text(lower, Align::Left, 12, noted, note);
    }
}
