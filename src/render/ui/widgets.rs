//! The parts windows are made of, each drawn one way everywhere: a window
//! with its title bar and close button, buttons, rows, headings, bars and
//! tooltips, in the colours of [`super::theme`]. A window lays its boxes
//! out itself and hit-tests the same boxes.

pub mod rich;

pub use rich::{plain_lines, Ink, Rich, Span};

use super::shape::Shape;
use super::theme::{self, Rgba};
use super::{Align, Rect, UiElement};

/// How a button (or tab, chip or row) looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Normal,
    /// On, chosen or open.
    On,
    /// Something wrong, or that destroys.
    Danger,
    /// Something to see to before it is.
    Caution,
    /// Nothing to do now.
    Off,
}

impl Look {
    /// `On` if `on`, else `Normal`.
    pub fn on(on: bool) -> Self {
        if on {
            Look::On
        } else {
            Look::Normal
        }
    }

    /// Its fill, the line round it and its text.
    pub fn colors(self, hovered: bool) -> (Rgba, Rgba, Rgba) {
        use theme::*;
        match (self, hovered) {
            (Look::Normal, false) => (SURFACE, EDGE, TEXT),
            (Look::Normal, true) => (SURFACE_HOVER, WINDOW_EDGE, TEXT),
            (Look::On, false) => (ACCENT, ACCENT_EDGE, TEXT),
            (Look::On, true) => (ACCENT_HOVER, ACCENT_EDGE, TEXT),
            (Look::Danger, false) => (DANGER, DANGER_EDGE, TEXT),
            (Look::Danger, true) => (DANGER_HOVER, DANGER_EDGE, TEXT),
            (Look::Caution, false) => (CAUTION, CAUTION_EDGE, TEXT),
            (Look::Caution, true) => (CAUTION_HOVER, CAUTION_EDGE, TEXT),
            (Look::Off, _) => (SURFACE_OFF, EDGE, TEXT_OFF),
        }
    }
}

/// About how wide `text` is at `size`, in pixels: near enough to make room
/// for it without the font at hand (a [`UiElement::Label`] that turns out
/// too narrow cuts its text to fit).
pub fn text_width(text: &str, size: u32) -> i32 {
    let em = |c: char| match c {
        '\'' | ',' | '.' | ':' | ';' | '·' | ' ' => 224,
        'l' | '|' | 'i' | '!' | 'I' | 'j' => 254,
        '(' | ')' | '[' | ']' | '*' | '°' => 336,
        '{' | '}' | '1' | '"' | 'f' | 'r' => 384,
        't' | '-' | '↑' | '↓' | '_' => 420,
        '/' | 'z' | 'v' | '×' | '\\' | 'x' | '7' | 's' => 505,
        '?' | 'L' | 'c' | 'k' | '+' | '=' | '−' => 548,
        'O' | 'H' | 'N' | 'Q' | 'U' | '▲' | '▼' | 'D' => 680,
        '#' | 'w' | '→' | '←' | '—' => 725,
        'C' | '&' | 'B' | '…' | '0' | '^' | 'G' | 'R' => 655,
        '$' | '8' | 'S' | 'X' | 'A' | 'K' | 'P' | 'V' | '6' | '9' | 'Y' => 626,
        'M' | '@' | '%' | 'm' | 'W' => 835,
        _ => 584,
    };
    let ems: u64 = text.chars().map(em).sum();
    (ems * u64::from(size)).div_ceil(100_000) as i32
}

/// One line of text along `rect`, in the middle of its height.
pub fn label(rect: Rect, align: Align, size: u32, color: Rgba, text: impl Into<Rich>) -> UiElement {
    UiElement::Label {
        rect,
        align,
        size,
        color,
        text: text.into(),
    }
}

/// A box with a line round it.
pub fn boxed(rect: Rect, fill: Rgba, edge: Rgba) -> UiElement {
    UiElement::Frame {
        rect,
        fill,
        edge,
        cut: theme::CUT,
        raised: false,
    }
}

/// A button with `text` in its middle.
pub fn button(r: Rect, text: &str, look: Look, hovered: bool) -> Vec<UiElement> {
    let (fill, edge, color) = look.colors(hovered);
    let mut out = vec![boxed(r, fill, edge)];
    out.push(label(
        r.inset(6, 0),
        Align::Centre,
        theme::BODY,
        color,
        text,
    ));
    out
}

/// A button with `text` at its left and the key that does the same at its
/// right.
pub fn key_button(r: Rect, text: &str, key: &str, look: Look, hovered: bool) -> Vec<UiElement> {
    let (fill, edge, color) = look.colors(hovered);
    let inner = r.inset(theme::PAD, 0);
    let key_color = if look == Look::On {
        color
    } else {
        theme::TEXT_DIM
    };
    vec![
        boxed(r, fill, edge),
        label(inner, Align::Left, theme::BODY, color, text),
        label(inner, Align::Right, theme::SMALL, key_color, key),
    ]
}

/// How wide a [`key_button`] is.
pub fn key_button_width(text: &str, key: &str) -> i32 {
    text_width(text, theme::BODY) + text_width(key, theme::SMALL) + 14 + 2 * theme::PAD
}

/// How wide a button with `text` is.
pub fn button_width(text: &str) -> i32 {
    text_width(text, theme::BODY) + 28
}

/// The rows of a long list, down one column and then the next.
#[derive(Debug, Clone, Copy)]
pub struct Rows {
    /// The first row.
    pub first: Rect,
    /// How far apart they are down a column.
    pub step: i32,
    /// How many there are in a column.
    pub lines: usize,
}

impl Rows {
    /// How wide `columns` of rows `w` wide are.
    pub fn width(columns: usize, w: i32) -> i32 {
        columns as i32 * (w + theme::PAD) - theme::PAD
    }

    /// Row `i`.
    pub fn at(&self, i: usize) -> Rect {
        let lines = self.lines.max(1);
        let (column, line) = ((i / lines) as i32, (i % lines) as i32);
        let x = self.first.x + column * (self.first.w as i32 + theme::PAD);
        Rect {
            x,
            y: self.first.y + line * self.step,
            ..self.first
        }
    }
}

/// A box to search with, `typing` when keys go to it. Room for a button that
/// empties it is left at its right.
pub fn search_box(r: Rect, search: &str, typing: bool, hovered: bool) -> Vec<UiElement> {
    let edge = match (typing, hovered) {
        (true, _) => theme::ACCENT_EDGE,
        (false, true) => theme::WINDOW_EDGE,
        _ => theme::EDGE,
    };
    let words = Rect::new(r.x + 10, r.y, r.w as i32 - 20 - r.h as i32, r.h as i32);
    let (text, color) = match (search, typing) {
        ("", false) => ("Search".to_string(), theme::TEXT_OFF),
        (search, typing) => {
            let caret = if typing { "|" } else { "" };
            (format!("{search}{caret}"), theme::TEXT)
        }
    };
    // The end of a long search shows: that is where it is typed.
    let mut from = text.as_str();
    while text_width(from, theme::SMALL) > words.w as i32 {
        let mut rest = from.chars();
        rest.next();
        from = rest.as_str();
    }
    let well = boxed(r, theme::WELL, edge);
    vec![well, label(words, Align::Left, theme::SMALL, color, from)]
}

/// The background of a row that can be clicked: filled while under the
/// mouse or chosen.
pub fn row_back(r: Rect, on: bool, hovered: bool) -> Option<UiElement> {
    let fill = match (on, hovered) {
        (true, false) => theme::ACCENT,
        (true, true) => theme::ACCENT_HOVER,
        (false, true) => theme::SURFACE_HOVER,
        (false, false) => return None,
    };
    Some(UiElement::Frame {
        rect: r,
        fill,
        edge: fill,
        cut: theme::CUT,
        raised: false,
    })
}

/// A window with no title bar: a readout or a group of buttons.
pub fn window(r: Rect) -> UiElement {
    UiElement::Frame {
        rect: r,
        fill: theme::WINDOW,
        edge: theme::WINDOW_EDGE,
        cut: theme::WINDOW_CUT,
        raised: true,
    }
}

/// Window `r` with `title` in its title bar and a close button there.
pub fn titled_window(r: Rect, title: &str, cursor: Option<(i32, i32)>) -> Vec<UiElement> {
    let close = close_button(r);
    let hovered = cursor.is_some_and(|(x, y)| close.contains(x, y));
    let look = if hovered { Look::Danger } else { Look::Normal };
    let mut out = titled(r, title, close.x);
    let (fill, edge, color) = look.colors(hovered);
    out.push(boxed(close, fill, edge));
    out.push(label(close, Align::Centre, 2400, color, "×"));
    out
}

/// Window `r` with `title` in its title bar and no close button.
pub fn plain_titled_window(r: Rect, title: &str) -> Vec<UiElement> {
    titled(r, title, r.right())
}

/// A title as windows show it.
pub fn title_words(title: &str) -> String {
    title.to_uppercase()
}

/// The orange mark before a window's title: how wide, with the space after.
const MARK_W: i32 = 3;
pub const TITLE_INDENT: i32 = MARK_W + 9;

/// Window `r` and its title, which ends before `end`.
fn titled(r: Rect, title: &str, end: i32) -> Vec<UiElement> {
    let bar = title_bar(r);
    let left = bar.x + theme::PAD;
    let mark = Rect::new(left, bar.centre().1 - 7, MARK_W, 15);
    let words = left + TITLE_INDENT;
    let text = Rect::new(words, bar.y, end - words - 6, theme::TITLE_H);
    let mut out = vec![window(r)];
    out.extend(title_back(r));
    out.push(super::filled(mark, theme::HEAT));
    let title = title_words(title);
    out.push(label(text, Align::Left, theme::TITLE, theme::TEXT, title));
    out
}

/// The title bar's fill, cut where the window is, and the line under it,
/// brightest at the title.
fn title_back(r: Rect) -> [UiElement; 2] {
    let bar = title_bar(r).inset(1, 1);
    let cuts = [theme::WINDOW_CUT as u8, 0, 0, 0];
    let under = Rect {
        y: bar.bottom(),
        h: 1,
        ..bar
    };
    let line = Shape::fade(under, true, theme::HOLO, theme::EDGE);
    [
        UiElement::Shape(Shape::plate(bar, cuts, (0, 0, 0, 0), theme::TITLE_BAR)),
        UiElement::Shape(line),
    ]
}

/// The title bar of window `r`.
pub fn title_bar(r: Rect) -> Rect {
    Rect {
        h: theme::TITLE_H as u32,
        ..r
    }
}

/// The close button of window `r`, at its title bar's right end.
pub fn close_button(r: Rect) -> Rect {
    let side = theme::TITLE_H - 16;
    Rect::new(r.right() - side - 8, r.y + 8, side, side)
}

/// A group's heading in `r`, with a line after it to `r`'s end.
pub fn heading(r: Rect, text: &str) -> Vec<UiElement> {
    let text = title_words(text);
    let from = r.x + text_width(&text, theme::SMALL) + 12;
    let rule = Rect::new(from, r.centre().1, r.right() - from, 1);
    let gone = (theme::EDGE.0, theme::EDGE.1, theme::EDGE.2, 0);
    vec![
        label(r, Align::Left, theme::SMALL, theme::TEXT_HEADING, text),
        UiElement::Shape(Shape::fade(rule, true, theme::EDGE, gone)),
    ]
}

/// A bar in `r`, `done` of `total` of it filled.
pub fn bar(r: Rect, (done, total): (u64, u64), fill: Rgba) -> Vec<UiElement> {
    let inner = r.inset(1, 1);
    let w = u64::from(inner.w) * done.min(total) / total.max(1);
    let mut out = vec![UiElement::Frame {
        rect: r,
        fill: theme::TRACK,
        edge: theme::EDGE,
        cut: (r.h / 3).min(3),
        raised: false,
    }];
    if w > 0 {
        out.push(super::filled(
            Rect {
                w: w as u32,
                ..inner
            },
            fill,
        ));
    }
    out
}

/// The box of segment `i` (from 0) of a bar in `r` of `total`.
pub fn bar_segment(r: Rect, i: u32, total: u32) -> Rect {
    const BETWEEN: i32 = 4;
    let each = (r.w as i32 + BETWEEN) / total.max(1) as i32 - BETWEEN;
    Rect::new(r.x + i as i32 * (each + BETWEEN), r.y, each, r.h as i32)
}

/// A bar in `r` of `total` segments, the first `done` filled.
pub fn bar_segments(r: Rect, (done, total): (u32, u32), fill: Rgba) -> Vec<UiElement> {
    let segment = |i: u32| {
        let color = if i < done { fill } else { theme::TRACK };
        UiElement::Frame {
            rect: bar_segment(r, i, total),
            fill: color,
            edge: color,
            cut: 3,
            raised: false,
        }
    };
    (0..total).map(segment).collect()
}

/// A tooltip: a title, then rows of a name and an amount, with a note
/// under them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tooltip {
    pub title: Rich,
    pub rows: Vec<(Rich, Rich)>,
    pub note: String,
}

impl Tooltip {
    const ROW_H: i32 = 24;
    /// The most rows in one column; more make another.
    const COLUMN: usize = 20;
    /// Space between two columns.
    const BETWEEN: i32 = 28;

    /// Its size, and how wide each column is.
    fn size(&self) -> (i32, i32, i32) {
        let row = |(name, amount): &(Rich, Rich)| {
            text_width(name, theme::BODY) + 28 + text_width(amount, theme::BODY)
        };
        let columns = self.rows.len().div_ceil(Self::COLUMN).max(1) as i32;
        let title = text_width(&self.title, theme::BODY);
        let note = text_width(&self.note, theme::SMALL);
        let words = title.max(note).max(180);
        let rows = self.rows.iter().map(row).max().unwrap_or(0);
        let gaps = (columns - 1) * Self::BETWEEN;
        let each = rows.max((words - gaps + columns - 1) / columns);
        let w = each * columns + gaps + 2 * theme::PAD;
        let lines = self.lines() as i32;
        let rule = if lines == 0 { 0 } else { 8 };
        let note = if self.note.is_empty() {
            0
        } else {
            Self::ROW_H + 4
        };
        (w, Self::ROW_H * (lines + 1) + rule + note + 2 * 10, each)
    }

    /// How wide it is drawn.
    pub fn width(&self) -> i32 {
        self.size().0
    }

    /// How many rows deep it is: its columns as even as they can be.
    fn lines(&self) -> usize {
        let columns = self.rows.len().div_ceil(Self::COLUMN).max(1);
        self.rows.len().div_ceil(columns)
    }

    /// Drawn under the pointer at `(x, y)`, or over it where there is no
    /// room below, so that it never hides what is pointed at.
    pub fn at_pointer(&self, (x, y): (i32, i32), win: (u32, u32)) -> Vec<UiElement> {
        let h = self.size().1;
        let below = y + 26;
        let room = win.1 as i32 - theme::SCREEN_MARGIN;
        let y = if below + h <= room { below } else { y - h - 14 };
        self.elements((x + 14, y), win)
    }

    /// Drawn with its top-left at `(x, y)`, moved to be all in window `win`.
    pub fn elements(&self, (x, y): (i32, i32), (win_w, win_h): (u32, u32)) -> Vec<UiElement> {
        let (w, h, each) = self.size();
        let keep =
            |at: i32, size: i32, all: u32| at.min(all as i32 - theme::SCREEN_MARGIN - size).max(0);
        let r = Rect::new(keep(x, w, win_w), keep(y, h, win_h), w, h);
        let line = |y: i32| Rect::new(r.x + theme::PAD, y, w - 2 * theme::PAD, Self::ROW_H);
        let mut at = r.y + 10;
        let mut out = vec![window(r)];
        let (body, heading) = (theme::BODY, theme::TEXT_HEADING);
        out.push(label(line(at), Align::Left, body, heading, &self.title));
        at += Self::ROW_H;
        let lines = self.lines();
        if lines > 0 {
            let rule = Rect {
                h: 1,
                ..line(at + 3)
            };
            out.push(super::filled(rule, theme::EDGE));
            at += 8;
        }
        for (i, (name, amount)) in self.rows.iter().enumerate() {
            let (column, down) = ((i / lines) as i32, (i % lines) as i32);
            let x = r.x + theme::PAD + column * (each + Self::BETWEEN);
            let row = Rect::new(x, at + down * Self::ROW_H, each, Self::ROW_H);
            out.push(label(row, Align::Left, body, theme::TEXT, name));
            out.push(label(row, Align::Right, body, theme::TEXT_DIM, amount));
        }
        at += lines as i32 * Self::ROW_H;
        if !self.note.is_empty() {
            let color = theme::TEXT_DIM;
            out.push(label(
                line(at + 4),
                Align::Left,
                theme::SMALL,
                color,
                &self.note,
            ));
        }
        out
    }
}

#[cfg(test)]
mod tests;
