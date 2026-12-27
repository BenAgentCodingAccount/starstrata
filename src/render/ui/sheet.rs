//! A window drawn and its clickable places noted down in one go, so that the
//! two can't differ.

use super::theme::{self, Rgba};
use super::widgets::{self, label, Look, Rich};
use super::{Align, Rect, UiElement};

/// What is drawn so far, and what a click where does.
#[derive(Debug)]
pub struct Sheet<H> {
    pub ui: Vec<UiElement>,
    /// Later ones lie on earlier ones.
    pub spots: Vec<(Rect, H)>,
    pub cursor: Option<(i32, i32)>,
}

impl<H: Copy> Sheet<H> {
    pub fn new(cursor: Option<(i32, i32)>) -> Self {
        Self {
            ui: Vec::new(),
            spots: Vec::new(),
            cursor,
        }
    }

    /// What a click at `(x, y)` does.
    pub fn at(&self, (x, y): (i32, i32)) -> Option<H> {
        let mut all = self.spots.iter().rev();
        all.find(|(r, _)| r.contains(x, y)).map(|s| s.1)
    }

    pub fn hovers(&self, r: Rect) -> bool {
        self.cursor.is_some_and(|(x, y)| r.contains(x, y))
    }

    pub fn spot(&mut self, r: Rect, does: H) {
        self.spots.push((r, does));
    }

    /// Words in body size.
    pub fn say(&mut self, r: Rect, align: Align, color: Rgba, text: impl Into<Rich>) {
        self.ui.push(label(r, align, theme::BODY, color, text));
    }

    /// Words in small size.
    pub fn note(&mut self, r: Rect, align: Align, color: Rgba, text: impl Into<Rich>) {
        self.ui.push(label(r, align, theme::SMALL, color, text));
    }

    /// A button that does `does`; one that does nothing now with `None`.
    pub fn button(&mut self, r: Rect, word: &str, look: Look, does: Option<H>) {
        let look = if does.is_some() { look } else { Look::Off };
        let hovered = does.is_some() && self.hovers(r);
        self.ui.extend(widgets::button(r, word, look, hovered));
        self.spots.extend(does.map(|d| (r, d)));
    }

    /// The background of a row that does `does` when clicked.
    pub fn row(&mut self, r: Rect, on: bool, does: H) {
        self.ui.extend(widgets::row_back(r, on, self.hovers(r)));
        self.spot(r, does);
    }

    /// Minus, a number that can be typed, plus: in `r`. `typed` is what was
    /// typed so far while it is.
    pub fn stepper(
        &mut self,
        r: Rect,
        (n, typed): (u16, Option<&str>),
        [less, more, edit]: [Option<H>; 3],
    ) {
        let side = r.h as i32;
        let field = Rect::new(r.x + side + 4, r.y, r.w as i32 - 2 * side - 8, r.h as i32);
        let plus = Rect::new(r.right() - side, r.y, side, side);
        self.button(Rect { w: r.h, ..r }, "−", Look::Normal, less);
        self.button(plus, "+", Look::Normal, more);
        let edge = match (typed, self.hovers(field)) {
            (Some(_), _) => theme::ACCENT_EDGE,
            (None, true) => theme::WINDOW_EDGE,
            (None, false) => theme::EDGE,
        };
        self.ui.push(widgets::boxed(field, theme::WELL, edge));
        let words = typed.map_or_else(|| n.to_string(), |t| format!("{t}|"));
        self.say(field, Align::Centre, theme::TEXT, words);
        self.spots.extend(edit.map(|d| (field, d)));
    }

    /// A thin bar at the right edge of `r` that shows which of `len` lines
    /// the `shown` from `first` are; nothing when all are.
    pub fn scroll_bar(&mut self, r: Rect, (first, shown, len): (usize, usize, usize)) {
        if len <= shown {
            return;
        }
        let part = |n: usize| (r.h as usize * n / len) as i32;
        let track = Rect::new(r.right() - 4, r.y, 4, r.h as i32);
        let thumb = Rect::new(track.x, r.y + part(first), 4, part(shown).max(12));
        self.ui.push(super::filled(track, theme::TRACK));
        self.ui.push(super::filled(thumb, theme::WINDOW_EDGE));
    }
}

/// Where a list of `len` with room for `shown` starts, wished to at `first`.
pub fn first_line(first: usize, shown: usize, len: usize) -> usize {
    first.min(len.saturating_sub(shown))
}
