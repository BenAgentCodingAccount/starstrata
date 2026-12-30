//! The parts windows are made of, each drawn one way everywhere: a window
//! with its title bar and close button, buttons, rows, headings, bars and
//! tooltips, in the colours of [`super::theme`]. A window lays its boxes
//! out itself and hit-tests the same boxes.

pub mod rich;
mod tooltip;

pub use rich::{plain_lines, Ink, Rich, Span};
pub use tooltip::Tooltip;

use super::shape::Shape;
use super::theme::{self, Rgba};
use super::{mono_text_width, Align, Dept, Face, Rect, UiElement};
use crate::render::snapshot::SpriteId;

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
            (Look::On, false) => (ACCENT, ACCENT_LINE, TEXT),
            (Look::On, true) => (ACCENT_HOVER, ACCENT_LINE, TEXT),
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
/// too narrow cuts its text to fit). In the face [`label`] gives it.
pub fn text_width(text: &str, size: u32) -> i32 {
    if Face::of(text) == Face::Mono {
        return mono_text_width(text, size);
    }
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

/// One line of text along `rect`, in the middle of its height: figures in
/// the figures' face ([`Face::of`]).
pub fn label(rect: Rect, align: Align, size: u32, color: Rgba, text: impl Into<Rich>) -> UiElement {
    let text = text.into();
    UiElement::Label {
        rect,
        align,
        face: Face::of(&text),
        size,
        color,
        text,
    }
}

/// [`label`] in the figures' face whatever it says: a key or a tag, small.
pub fn mono(rect: Rect, align: Align, color: Rgba, text: &str) -> UiElement {
    UiElement::Label {
        rect,
        align,
        face: Face::Mono,
        size: theme::SMALL,
        color,
        text: text.into(),
    }
}

/// [`label`] in the machines' heavy capitals: the readout of a machine.
pub fn machine(
    rect: Rect,
    align: Align,
    size: u32,
    color: Rgba,
    text: impl Into<Rich>,
) -> UiElement {
    UiElement::Label {
        rect,
        align,
        face: Face::Machine,
        size,
        color,
        text: text.into(),
    }
}

/// A small slanted remark, beside what is said.
pub fn note(rect: Rect, color: Rgba, text: &str) -> UiElement {
    UiElement::Label {
        rect,
        align: Align::Left,
        face: Face::Note,
        size: theme::SMALL,
        color,
        text: text.into(),
    }
}

/// A small flat box with a key or a tag in it.
pub fn chip(r: Rect, color: Rgba, text: &str) -> [UiElement; 2] {
    let back = Shape::plate(r, [0; 4], theme::EDGE, theme::WELL);
    [UiElement::Shape(back), mono(r, Align::Centre, color, text)]
}

/// How wide a [`chip`] with `text` is.
pub fn chip_width(text: &str) -> i32 {
    (mono_text_width(text, theme::SMALL) + 8).max(20)
}

/// A flat box with a line round it: a well, a slot, a field.
pub fn boxed(rect: Rect, fill: Rgba, edge: Rgba) -> UiElement {
    UiElement::Frame {
        rect,
        fill,
        edge,
        cut: 0,
        raised: false,
    }
}

/// What a button is drawn on: only what can be clicked has its corners cut.
pub fn plate(rect: Rect, fill: Rgba, edge: Rgba) -> UiElement {
    UiElement::Frame {
        rect,
        fill,
        edge,
        cut: theme::CUT,
        raised: false,
    }
}

/// The bright bar down the left of what is on, clear of its cut corner.
pub fn on_bar(r: Rect, cut: u32) -> UiElement {
    let top = r.y + 1 + cut as i32;
    let bar = Rect::new(r.x + 1, top, 3, r.bottom() - 1 - top);
    let color = theme::ACCENT_EDGE;
    UiElement::Shape(Shape::fade(bar, false, color, color))
}

/// A button without its words, `edge` round it.
pub fn button_back(r: Rect, look: Look, hovered: bool) -> Vec<UiElement> {
    let (fill, edge, _) = look.colors(hovered);
    let mut out = vec![plate(r, fill, edge)];
    out.extend((look == Look::On).then(|| on_bar(r, theme::CUT)));
    out
}

/// A button with `text` in its middle.
pub fn button(r: Rect, text: &str, look: Look, hovered: bool) -> Vec<UiElement> {
    let color = look.colors(hovered).2;
    let mut out = button_back(r, look, hovered);
    out.push(label(
        r.inset(6, 0),
        Align::Centre,
        theme::BODY,
        color,
        text,
    ));
    out
}

/// A button with `text` at its left and the key that does the same in a
/// [`chip`] at its right.
pub fn key_button(r: Rect, text: &str, key: &str, look: Look, hovered: bool) -> Vec<UiElement> {
    let color = look.colors(hovered).2;
    let mut out = button_back(r, look, hovered);
    let words = Rect::new(
        r.x + KEY_PAD,
        r.y,
        text_width(text, theme::BODY) + 6,
        r.h as i32,
    );
    out.push(label(words, Align::Left, theme::BODY, color, text));
    let side = 20;
    let w = chip_width(key);
    let at = Rect::new(r.right() - 8 - w, r.centre().1 - side / 2, w, side);
    let key_color = if look == Look::Off {
        color
    } else {
        theme::TEXT_DIM
    };
    out.extend(chip(at, key_color, key));
    out
}

/// Before the words of a [`key_button`].
const KEY_PAD: i32 = 12;

/// How wide a [`key_button`] is.
pub fn key_button_width(text: &str, key: &str) -> i32 {
    KEY_PAD + text_width(text, theme::BODY) + 10 + chip_width(key) + 8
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

/// A box to search with, `typing` when keys go to it. Dept for a button that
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
/// mouse or chosen, and then with the bar of what is on.
pub fn row_back(r: Rect, on: bool, hovered: bool) -> Vec<UiElement> {
    let fill = match (on, hovered) {
        (true, false) => theme::ACCENT,
        (true, true) => theme::ACCENT_HOVER,
        (false, true) => theme::SURFACE_HOVER,
        (false, false) => return Vec::new(),
    };
    let mut out = vec![boxed(r, fill, fill)];
    out.extend(on.then(|| on_bar(r, 0)));
    out
}

/// A window with no title bar, solid: a tooltip or a menu.
pub fn window(r: Rect) -> UiElement {
    framed(r, theme::WINDOW)
}

/// A readout that is always there: the map shows through a little.
pub fn readout(r: Rect) -> UiElement {
    framed(r, theme::READOUT)
}

fn framed(r: Rect, fill: Rgba) -> UiElement {
    UiElement::Frame {
        rect: r,
        fill,
        edge: theme::WINDOW_EDGE,
        cut: theme::WINDOW_CUT,
        raised: true,
    }
}

/// Window `r` with `title` in its title bar and a close button there, and
/// the tab of the `dept` it belongs to.
pub fn titled_window(
    r: Rect,
    dept: Dept,
    title: &str,
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let close = close_button(r);
    let hovered = cursor.is_some_and(|(x, y)| close.contains(x, y));
    let look = if hovered { Look::Danger } else { Look::Normal };
    let mut out = titled(r, dept, title, close.x);
    let (fill, edge, color) = look.colors(hovered);
    out.push(plate(close, fill, edge));
    out.push(label(close, Align::Centre, 2400, color, "×"));
    out
}

/// Window `r` with `title` in its title bar and no close button.
pub fn plain_titled_window(r: Rect, dept: Dept, title: &str) -> Vec<UiElement> {
    titled(r, dept, title, r.right())
}

/// A title as windows show it.
pub fn title_words(title: &str) -> String {
    title.to_uppercase()
}

/// Window `r` and its title, which ends before `end`.
fn titled(r: Rect, dept: Dept, title: &str, end: i32) -> Vec<UiElement> {
    let bar = title_bar(r);
    let left = bar.x + theme::PAD;
    let text = Rect::new(left, bar.y, end - left - 6, theme::TITLE_H);
    let tab = Rect::new(r.x + theme::WINDOW_CUT as i32, r.y, 64, 3);
    let mut out = vec![window(r)];
    out.extend(title_back(r));
    out.push(super::filled(tab, dept.color()));
    let title = title_words(title);
    out.push(label(text, Align::Left, theme::TITLE, theme::TEXT, title));
    out
}

/// The title bar's fill, cut where the window is, and the line under it.
fn title_back(r: Rect) -> [UiElement; 2] {
    let bar = title_bar(r).inset(1, 1);
    let cuts = [theme::WINDOW_CUT as u8, 0, 0, 0];
    let under = Rect {
        y: bar.bottom(),
        h: 1,
        ..bar
    };
    [
        UiElement::Shape(Shape::plate(bar, cuts, (0, 0, 0, 0), theme::TITLE_BAR)),
        super::filled(under, theme::EDGE),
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
    let from = r.x + text_width(&text, theme::HEADING) + 12;
    let rule = Rect::new(from, r.centre().1, (r.right() - from).max(0), 1);
    vec![
        label(r, Align::Left, theme::HEADING, theme::TEXT_HEADING, text),
        super::filled(rule, theme::EDGE),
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
        cut: 0,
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

/// A live reading in `r`: `filled` thousandths of its pieces lit in
/// `color`. (A [`bar`] is how far something has come.)
pub fn meter(r: Rect, filled: u16, color: Rgba) -> [UiElement; 2] {
    let back = Shape::plate(r, [0; 4], theme::EDGE, theme::TRACK);
    let inner = r.inset(2, 2);
    let pieces = (inner.w / 9).clamp(1, 60) as u8;
    let off = theme::faint_off(color);
    let lit = Shape::meter(inner, pieces, filled, color, off);
    [back, lit].map(UiElement::Shape)
}

/// The sign of trouble in the square `r`, told by its shape as well as its
/// colour: a diamond for what kills, a triangle for what to take care of.
pub fn sign(r: Rect, deadly: bool) -> Vec<UiElement> {
    if !deadly {
        return vec![label(r, Align::Centre, theme::TITLE, theme::WARN, "▲")];
    }
    let cut = (r.w / 2) as u8;
    let white = theme::TEXT;
    let back = Shape::plate(r, [cut; 4], white, white);
    let ink = theme::DANGER;
    vec![
        UiElement::Shape(back),
        label(r, Align::Centre, theme::BODY, ink, "!"),
    ]
}

/// The one figure a window is about, large, under `name` and with `unit`
/// small after it; about how wide it all is.
pub fn figure(r: Rect, name: &str, value: &str, unit: &str) -> (Vec<UiElement>, i32) {
    let name = title_words(name);
    let wide = text_width(value, theme::DISPLAY) + 4;
    let high = r.h as i32 - 16;
    let over = Rect { h: 16, ..r };
    let big = Rect::new(r.x, r.y + 16, wide, high);
    let small = text_width(unit, theme::SMALL) + 4;
    // On the figure's own line, not in the middle of its height.
    let after = Rect::new(big.right() + 4, big.y + 5, small, high);
    let all = text_width(&name, theme::HEADING).max(wide + 4 + small);
    let left = Align::Left;
    let drawn = vec![
        label(over, left, theme::HEADING, theme::TEXT_HEADING, name),
        label(big, left, theme::DISPLAY, theme::TEXT, value),
        label(after, left, theme::SMALL, theme::TEXT_DIM, unit),
    ];
    (drawn, all)
}

/// The back of line `i` of a table: every other one a little darker, a
/// hairline under it, lit from end to end under the mouse, and with the
/// bar of what is on where something is chosen in it.
pub fn table_row(r: Rect, i: usize, on: bool, hovered: bool) -> Vec<UiElement> {
    let fill = match (on, hovered) {
        (true, true) => theme::ACCENT_HOVER,
        (true, false) => theme::ACCENT_ROW,
        (false, true) => theme::SURFACE,
        (false, false) if i.is_multiple_of(2) => theme::ZEBRA,
        _ => theme::WINDOW,
    };
    let under = Rect::new(r.x, r.bottom() - 1, r.w as i32, 1);
    let mut out = vec![super::filled(r, fill), super::filled(under, theme::EDGE)];
    out.extend(on.then(|| on_bar(r, 0)));
    out
}

/// A thing's picture in a square well.
pub fn slot(r: Rect, sprite: Option<SpriteId>, tint: Option<(u8, u8, u8)>) -> Vec<UiElement> {
    let mut out = vec![boxed(r, theme::WELL, theme::EDGE)];
    out.extend(sprite.map(|sprite| UiElement::Sprite {
        x: r.x + 3,
        y: r.y + 3,
        size: r.w.saturating_sub(6),
        sprite,
        tint,
    }));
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
            cut: 0,
            raised: false,
        }
    };
    (0..total).map(segment).collect()
}

#[cfg(test)]
mod tests;
