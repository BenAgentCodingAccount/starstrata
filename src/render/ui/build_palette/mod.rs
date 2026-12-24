//! The free camera's build palette: a button for each kind of thing along
//! the top, with an arrow at either end that steps through them, and under
//! them a button for each thing of the kind shown, with what it costs.
//! Laid out, drawn and hit-tested here from a [`PaletteView`]; what the
//! things are and what a click does is the window game's
//! (`src/app/graphics/build_mode.rs`).

use super::widgets::{self, boxed, button, label, titled_window, Look, Rich};
use super::{theme, Align, Rect, UiElement};
use crate::render::snapshot::SpriteId;

/// The window's width, less in a narrow one.
const WIDTH: i32 = 1040;
const PAD: i32 = 18;
const GAP: i32 = 8;
const TAB_H: i32 = 42;
/// The arrows beside the tabs.
const ARROW_W: i32 = 42;
/// A thing's button, less where they would not fit.
const ROW_H: (i32, i32) = (34, 46);
const HINT_H: i32 = 28;
/// The narrowest a column of things is.
const COLUMN_W: i32 = 300;
/// The chosen colour's name, left of the colours.
const SWATCH_NAME_W: i32 = 190;
/// How many things' room the row of colours takes at most: one line of
/// the most columns there can be.
pub const SWATCH_ROOM: usize = (WIDTH / COLUMN_W) as usize;

/// What the palette shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PaletteView {
    /// The kinds' names, and which is shown.
    pub tabs: Vec<String>,
    pub tab: usize,
    /// The things of that kind: a name and what it costs or does.
    pub rows: Vec<(String, Rich)>,
    /// Each one's picture, as many as `rows`.
    pub icons: Vec<Option<SpriteId>>,
    /// The colours to choose from, in a row over the things, and which is
    /// chosen: the pictures are drawn in it. None for most kinds.
    pub swatches: Vec<(String, (u8, u8, u8))>,
    pub swatch: usize,
    /// The one the keys are on.
    pub selected: usize,
    /// The most things any kind has: the window keeps one size. A kind
    /// with colours counts [`SWATCH_ROOM`] more.
    pub most_rows: usize,
}

/// What of the palette is under a pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteHit {
    Outside,
    /// On the window, on nothing in it.
    Panel,
    Close,
    /// The arrows: the kind before, and the next.
    Previous,
    Next,
    Tab(usize),
    Row(usize),
    Swatch(usize),
}

/// Where everything is.
struct Layout {
    window: Rect,
    previous: Rect,
    next: Rect,
    tabs: Vec<Rect>,
    swatches: Vec<Rect>,
    /// The chosen colour's name.
    swatch_name: Rect,
    rows: Vec<Rect>,
    hint: Rect,
}

fn layout(view: &PaletteView, (win_w, win_h): (u32, u32)) -> Layout {
    let (win_w, win_h) = (win_w as i32, win_h as i32);
    let w = WIDTH.min(win_w - 2 * theme::SCREEN_MARGIN).max(1);
    let inner = w - 2 * PAD;
    let top = theme::TITLE_H + PAD + TAB_H + PAD;
    let room = win_h - 2 * theme::SCREEN_MARGIN - top - HINT_H - 6;
    // As many columns as are needed, of those the width has room for.
    let most = view.most_rows.max(view.rows.len()).max(1) as i32;
    let widest = ((inner + GAP) / (COLUMN_W + GAP)).max(1);
    let fit = (room / (ROW_H.1 + GAP)).max(1);
    let wanted = if most > 6 { 2 } else { 1 };
    let columns = (most + fit - 1).div_euclid(fit).max(wanted).min(widest);
    let lines = (most + columns - 1) / columns;
    let row_h = (room / lines - GAP).clamp(ROW_H.0, ROW_H.1);
    let h = top + lines * (row_h + GAP) + HINT_H + 6;
    let window = Rect::new(((win_w - w) / 2).max(0), ((win_h - h) / 2).max(0), w, h);

    let (left, tab_y) = (window.x + PAD, window.y + theme::TITLE_H + PAD);
    let previous = Rect::new(left, tab_y, ARROW_W, TAB_H);
    let next = Rect::new(left + inner - ARROW_W, tab_y, ARROW_W, TAB_H);
    // The tabs share what is between the arrows by how long their names are.
    let (from, count) = (previous.right() + GAP, view.tabs.len() as i32);
    let between = next.x - GAP - from - (count - 1) * GAP;
    let long: Vec<i32> = view.tabs.iter().map(|t| widgets::button_width(t)).collect();
    let all: i32 = long.iter().sum::<i32>().max(1);
    let mut x = from;
    let tabs = long.iter().map(|w| {
        let each = between * w / all;
        let r = Rect::new(x, tab_y, each, TAB_H);
        x += each + GAP;
        r
    });
    let tabs = tabs.collect();

    // The columns as even as they can be; one is enough for a short tab,
    // and leaves room for long costs.
    let line_h = row_h + GAP;
    let (first, lines) = match view.swatches.is_empty() {
        true => (window.y + top, lines),
        false => (window.y + top + line_h, lines - 1),
    };
    let named = Rect::new(left, window.y + top, SWATCH_NAME_W, row_h);
    let swatches = swatch_row(view.swatches.len(), named, left + inner);
    let count = view.rows.len() as i32;
    let columns = if count <= lines { 1 } else { columns };
    let each = (inner + GAP) / columns - GAP;
    let deep = ((count + columns - 1) / columns).max(1);
    let rows = (0..count).map(|i| {
        let (column, line) = (i / deep, i % deep);
        let x = left + column * (each + GAP);
        Rect::new(x, first + line * line_h, each, row_h)
    });
    Layout {
        previous,
        next,
        tabs,
        swatches,
        swatch_name: named,
        rows: rows.collect(),
        hint: Rect::new(left, window.bottom() - HINT_H - 6, inner, HINT_H),
        window,
    }
}

/// `count` squares from the right of `name` as far as `right`.
fn swatch_row(count: usize, name: Rect, right: i32) -> Vec<Rect> {
    let count = count as i32;
    let step = ((right - name.right()) / count.max(1)).min(name.h as i32 + 6);
    let size = step - 6;
    let y = name.y + (name.h as i32 - size) / 2;
    let at = |i| Rect::new(name.right() + i * step, y, size, size);
    (0..count).map(at).collect()
}

/// What of the palette is at pixel `(x, y)` of a window of `win`.
pub fn palette_hit(view: &PaletteView, win: (u32, u32), (x, y): (i32, i32)) -> PaletteHit {
    let at = layout(view, win);
    let on = |r: &Rect| r.contains(x, y);
    if !on(&at.window) {
        return PaletteHit::Outside;
    }
    if on(&widgets::close_button(at.window)) {
        return PaletteHit::Close;
    }
    if on(&at.previous) {
        return PaletteHit::Previous;
    }
    if on(&at.next) {
        return PaletteHit::Next;
    }
    if let Some(i) = at.tabs.iter().position(on) {
        return PaletteHit::Tab(i);
    }
    if let Some(i) = at.swatches.iter().position(on) {
        return PaletteHit::Swatch(i);
    }
    let row = at.rows.iter().position(on);
    row.map_or(PaletteHit::Panel, PaletteHit::Row)
}

/// The palette drawn, what is under `cursor` brighter.
pub fn palette_elements(
    view: &PaletteView,
    win: (u32, u32),
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let at = layout(view, win);
    let under = cursor.map(|c| palette_hit(view, win, c));
    let mut out = titled_window(at.window, "Build", cursor);
    for (r, mark, hit) in [
        (at.previous, "←", PaletteHit::Previous),
        (at.next, "→", PaletteHit::Next),
    ] {
        out.extend(button(r, mark, Look::Normal, under == Some(hit)));
    }
    for (i, (r, name)) in at.tabs.iter().zip(&view.tabs).enumerate() {
        let hovered = under == Some(PaletteHit::Tab(i));
        out.extend(button(*r, name, Look::on(i == view.tab), hovered));
    }
    out.extend(swatch_elements(view, &at, under));
    let tint = view.swatches.get(view.swatch).map(|s| s.1);
    for (i, (r, (name, cost))) in at.rows.iter().zip(&view.rows).enumerate() {
        // The mouse and the keys move the one mark.
        let look = Look::on(i == view.selected);
        let (fill, edge, color) = look.colors(under == Some(PaletteHit::Row(i)));
        out.push(boxed(*r, fill, edge));
        let mut inner = r.inset(theme::PAD, 0);
        if let Some(&Some(sprite)) = view.icons.get(i) {
            let size = r.h.saturating_sub(6).min(32);
            out.push(UiElement::Sprite {
                x: r.x + 4,
                y: r.y + (r.h - size) as i32 / 2,
                size,
                sprite,
                tint,
            });
            let past = size as i32 + 10 - (inner.x - r.x);
            inner = Rect::new(
                inner.x + past,
                inner.y,
                inner.w as i32 - past,
                inner.h as i32,
            );
        }
        let name_w = widgets::text_width(name, theme::BODY) + 6;
        let name_w = name_w.min(inner.w as i32 * 3 / 5);
        let left = Rect {
            w: name_w as u32,
            ..inner
        };
        let right = Rect::new(
            left.right() + 10,
            r.y,
            inner.right() - left.right() - 10,
            r.h as i32,
        );
        out.push(label(left, Align::Left, theme::BODY, color, name));
        // On the bright back of what is picked only plain text is clear.
        let (dim, cost) = match look {
            Look::On => (color, cost.unmarked()),
            _ => (theme::TEXT_DIM, cost.clone()),
        };
        out.push(label(right, Align::Right, theme::SMALL, dim, cost));
    }
    let hint = match view.swatches.is_empty() {
        true => "Left/Right: kind    Up/Down and Enter: pick    Esc: close",
        false => "Click a colour, then what to paint    Left/Right: kind    Esc: close",
    };
    let (size, color) = (theme::SMALL, theme::TEXT_DIM);
    out.push(label(at.hint, Align::Centre, size, color, hint));
    out
}

/// The colours, the chosen one ringed, and the name of the one the mouse
/// is on, else of the chosen one.
fn swatch_elements(view: &PaletteView, at: &Layout, under: Option<PaletteHit>) -> Vec<UiElement> {
    let mut out = Vec::new();
    for (i, (r, (_, (red, green, blue)))) in at.swatches.iter().zip(&view.swatches).enumerate() {
        let hovered = under == Some(PaletteHit::Swatch(i));
        let (_, edge, _) = Look::on(i == view.swatch).colors(hovered);
        if i == view.swatch {
            out.push(boxed(r.inset(-3, -3), theme::TEXT, theme::TEXT));
        }
        out.push(boxed(*r, (*red, *green, *blue, 255), edge));
    }
    let named = match under {
        Some(PaletteHit::Swatch(i)) => i,
        _ => view.swatch,
    };
    if let Some((name, _)) = view.swatches.get(named) {
        let words = format!("Colour: {name}");
        let (size, color) = (theme::BODY, theme::TEXT);
        out.push(label(at.swatch_name, Align::Left, size, color, words));
    }
    out
}

#[cfg(test)]
mod tests;
