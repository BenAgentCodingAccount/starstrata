//! Consoles: the glowing displays of a ship's and a station's computers, in
//! glass, light and thin lines, as the rest of the windows are not. The
//! parts they are made of are here ([`Deck`]); each console lays its own
//! out in its own file.
//!
//! What glows and moves is worked out by the graphics card ([`Shape`]), so
//! a console costs no more to show than a window.

pub mod helm;
pub mod machine;

use super::shape::{Kind, Shape};
use super::theme::{self, Rgba};
use super::widgets::{self, Rich};
use super::{Align, Rect, UiElement};

/// "12.3 l".
pub fn litres(ml: u64) -> String {
    format!("{}.{} l", ml / 1000, ml % 1000 / 100)
}

/// `color` at `alpha` of its opacity.
pub const fn see_through(color: Rgba, alpha: u8) -> Rgba {
    (color.0, color.1, color.2, alpha)
}

/// A console's window: a window as any other ([`widgets::titled_window`]),
/// glowing, with scan lines, bright corners and a `tag` by its close button.
pub fn frame(r: Rect, title: &str, tag: &str, cursor: Option<(i32, i32)>) -> Vec<UiElement> {
    let mut out = widgets::titled_window(r, title, cursor);
    let close = widgets::close_button(r);
    let tagged = Rect::new(close.x - 130, close.y, 118, close.h as i32);
    let (small, dim) = (theme::SMALL, theme::HOLO_DIM);
    out.push(widgets::label(tagged, Align::Right, small, dim, tag));
    let cut = theme::WINDOW_CUT as u8;
    let edge = see_through(theme::HOLO, 190);
    let clear = see_through(theme::GLASS, 0);
    let glow = Shape::plate(r, [cut, 0, cut, 0], edge, clear).glow(14);
    let scan = Shape::of(r.inset(2, 2), Kind::Scan, see_through(theme::HOLO, 11));
    out.extend([glow, scan].map(UiElement::Shape));
    out.extend(brackets(r, 26).map(|b| UiElement::Shape(b.glow(6))));
    out
}

/// Bright lines `long` pixels along the two corners of `r` that are whole.
fn brackets(r: Rect, long: i32) -> [Shape; 4] {
    let (right, low) = (r.right() - 1, r.bottom() - 1);
    [
        ((right - long, r.y), (right, r.y)),
        ((right, r.y), (right, r.y + long)),
        ((r.x, low - long), (r.x, low)),
        ((r.x, low), (r.x + long, low)),
    ]
    .map(|(from, to)| Shape::line(from, to, theme::HOLO_BRIGHT).width(8))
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
        self.out.push(UiElement::Label {
            rect,
            align,
            size: (size * self.percent) as u32,
            color,
            text: text.into(),
        });
    }

    fn cut(&self, v: i32) -> u8 {
        self.px(v).clamp(0, 255) as u8
    }

    /// A pane of glass with `title` in its corner and `tag` at its right;
    /// what is left of it below them.
    pub fn pane(&mut self, r: Rect, title: &str, tag: &str) -> Rect {
        let cuts = [self.cut(16), 0, self.cut(16), 0];
        let edge = see_through(theme::HOLO, 150);
        self.shape(Shape::plate(r, cuts, edge, theme::GLASS).glow(self.cut(9)));
        let scan = see_through(theme::HOLO, 13);
        let inner = r.inset(2, 2);
        self.shape(Shape::of(inner, Kind::Scan, scan));
        // Bright brackets at the corners that are whole.
        for bright in brackets(r, self.px(26)) {
            self.shape(bright.glow(self.cut(6)));
        }
        let (pad, head) = (self.px(14), self.px(30));
        let line = Rect::new(r.x + pad, r.y + self.px(3), r.w as i32 - 2 * pad, head);
        // A short bar before the title, clear of the cut corner.
        let mark = Rect::new(
            line.x + self.px(4),
            line.y + self.px(9),
            self.px(3),
            self.px(12),
        );
        self.shape(Shape::fade(mark, false, theme::HEAT, theme::HEAT));
        let words = Rect::new(
            mark.right() + self.px(7),
            line.y,
            line.w as i32 - self.px(14),
            head,
        );
        self.text(words, Align::Left, 13, theme::HOLO_BRIGHT, title);
        self.text(words, Align::Right, 12, theme::HOLO_DIM, tag);
        let under = Rect::new(line.x, line.bottom(), line.w as i32, 1);
        let gone = see_through(theme::HOLO, 0);
        self.shape(Shape::fade(
            under,
            true,
            see_through(theme::HOLO, 170),
            gone,
        ));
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
        let pieces = (r.w as i32 / self.px(9)).clamp(1, 60) as u8;
        let mut bar = Shape::meter(r, pieces, filled, color, see_through(color, 40));
        bar.kind = Kind::Meter {
            filled,
            slant: self.px(4) as i8,
        };
        self.shape(bar.glow(self.cut(5)));
    }

    /// A button: what it does, a word on how that stands, and its key.
    pub fn key(&mut self, r: Rect, (name, note, key): (&str, &str, &str), look: Key) {
        let hovered = self.cursor.is_some_and(|(x, y)| r.contains(x, y));
        let (line, fill, words) = match look {
            Key::Main | Key::On => (theme::HEAT, theme::HEAT_GLASS, theme::HEAT_BRIGHT),
            Key::Ready => (theme::HOLO, theme::GLASS_LIT, theme::HOLO_BRIGHT),
            Key::Off => (see_through(theme::HOLO, 60), theme::GLASS, theme::HOLO_OFF),
        };
        let (fill, glow) = if hovered && look != Key::Off {
            (see_through(line, 90), 14)
        } else {
            (fill, if look == Key::Off { 0 } else { 7 })
        };
        let cuts = [self.cut(10), 0, self.cut(10), 0];
        let plate = Shape::plate(r, cuts, line, fill).glow(self.cut(glow));
        self.shape(plate.throbs(look == Key::Main));
        let inner = r.inset(self.px(14), self.px(5));
        let half = inner.h as i32 / 2;
        let upper = Rect::new(inner.x, inner.y, inner.w as i32, half);
        let lower = Rect::new(inner.x, inner.y + half, inner.w as i32, half);
        self.text(upper, Align::Left, 15, words, name);
        self.text(upper, Align::Right, 12, see_through(words, 170), key);
        let noted = match look {
            Key::Off => theme::HOLO_OFF,
            _ => theme::HOLO_DIM,
        };
        self.text(lower, Align::Left, 12, noted, note);
    }
}
