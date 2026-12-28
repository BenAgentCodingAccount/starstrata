//! The resource readout down the window's left edge: a header (what is
//! counted; its buttons open the menu and collapse the rest), then each
//! category that has anything. By default a category is one line with how
//! many there are in all ("Medical items 34"), and what building runs on
//! has a line a kind, and how many are free where some are spoken for
//! ([`crate::game::view::ResourceRow`]). A click on a category switches it
//! between the two; the mouse on a line shows the breakdown
//! ([`readout_tooltip`]). Its menu ([`menu`]) picks what shows
//! ([`ResourcePrefs`]). Laid out, drawn and hit-tested here; what a click
//! does is the window game's.

mod menu;
mod prefs;
mod tooltip;

pub use menu::{menu_elements, menu_hit, menu_rows, ResourceMenu, ResourceMenuRow};
pub use prefs::{ItemShown, ResourcePrefs};
pub use tooltip::readout_tooltip;

use super::widgets::{button, label, readout, row_back, text_width, title_words, Ink, Look, Rich};
use super::{filled, mono_text_width, theme, Align, ItemIcons, Rect, UiElement};
use crate::game::view::{Amount, ResourceCategory, ResourceGroup, ResourceRow};

/// The readout's left and top edges.
const LEFT: i32 = theme::SCREEN_MARGIN;
const TOP: i32 = theme::SCREEN_MARGIN;
/// The readout's width.
const WIDTH: u32 = 272;
const HEADER_H: i32 = 34;
const ROW_H: i32 = 26;
const PAD: i32 = 12;
/// The header's buttons, at its right end: the menu's and the collapse
/// one's.
const SIDE: i32 = 26;
/// A kind's picture.
const ICON: u32 = 24;
/// How far in a listed kind starts.
const INDENT: i32 = 12;

/// A row of the readout under its header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadoutRow {
    Category(ResourceGroup),
    /// A kind of item, by id.
    Item(u16),
    /// This many more lines did not fit.
    More(usize),
    /// There is nothing to show.
    Empty,
}

/// What a click on the readout lands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadoutHit {
    /// The header: opens the menu.
    Header,
    /// The header's button: collapses the readout, or opens it out.
    Collapse,
    Row(ReadoutRow),
}

/// Every row there is to show, whether or not it fits.
pub fn readout_rows(all: &[ResourceCategory], prefs: &ResourcePrefs) -> Vec<ReadoutRow> {
    if prefs.collapsed {
        return Vec::new();
    }
    let mut out = Vec::new();
    for category in all {
        if prefs.hidden_categories.contains(&category.group) {
            continue;
        }
        let mut shown = category.rows.iter().filter(|r| prefs.shows(r)).peekable();
        if shown.peek().is_none() {
            continue;
        }
        out.push(ReadoutRow::Category(category.group));
        // In a category of one line, only what is pinned has its own too.
        let own_line = |r: &&ResourceRow| {
            prefs.lists(category.group) || prefs.item(r.item) == ItemShown::Pinned
        };
        out.extend(shown.filter(own_line).map(|r| ReadoutRow::Item(r.item)));
    }
    if out.is_empty() {
        out.push(ReadoutRow::Empty);
    }
    out
}

/// How much of `category` there is in all, but for what is hidden.
fn category_amount(category: &ResourceCategory, prefs: &ResourcePrefs) -> Amount {
    let shown = category.rows.iter().filter(|r| prefs.shows(r));
    shown.fold(Amount::default(), |sum, r| {
        let one = prefs.amount(r);
        Amount {
            total: sum.total + one.total,
            reserved: sum.reserved + one.reserved,
        }
    })
}

/// The header's box.
fn header_rect() -> Rect {
    Rect::new(LEFT, TOP, WIDTH as i32, HEADER_H)
}

/// The header's collapse button.
fn collapse_rect() -> Rect {
    let header = header_rect();
    Rect::new(header.right() - SIDE - 6, TOP + 4, SIDE, SIDE)
}

/// The header's button that opens the menu.
fn options_rect() -> Rect {
    Rect::new(collapse_rect().x - SIDE - 4, TOP + 4, SIDE, SIDE)
}

/// The rows with their boxes, down to `bottom`: what does not fit is
/// counted in the last.
fn placed(all: &[ResourceCategory], prefs: &ResourcePrefs, bottom: u32) -> Vec<(ReadoutRow, Rect)> {
    let mut rows = readout_rows(all, prefs);
    let first = TOP + HEADER_H + 5;
    let room = ((bottom as i32 - 5 - first) / ROW_H).max(1) as usize;
    if rows.len() > room {
        let left_out = rows.split_off(room - 1);
        rows.push(ReadoutRow::More(left_out.len()));
    }
    let boxed = |(i, row)| {
        let rect = Rect::new(LEFT, first + i as i32 * ROW_H, WIDTH as i32, ROW_H);
        (row, rect)
    };
    rows.into_iter().enumerate().map(boxed).collect()
}

/// What of the readout is at pixel `(x, y)`; it goes no lower than
/// `bottom`.
pub fn readout_hit(
    all: &[ResourceCategory],
    prefs: &ResourcePrefs,
    bottom: u32,
    (x, y): (i32, i32),
) -> Option<ReadoutHit> {
    if collapse_rect().contains(x, y) {
        return Some(ReadoutHit::Collapse);
    }
    if header_rect().contains(x, y) {
        return Some(ReadoutHit::Header);
    }
    let mut rows = placed(all, prefs, bottom).into_iter();
    rows.find(|(_, r)| r.contains(x, y))
        .map(|(row, _)| ReadoutHit::Row(row))
}

/// Where `row` is drawn, if it shows.
pub fn readout_rect(
    all: &[ResourceCategory],
    prefs: &ResourcePrefs,
    bottom: u32,
    row: ReadoutRow,
) -> Option<Rect> {
    let mut rows = placed(all, prefs, bottom).into_iter();
    rows.find(|(r, _)| *r == row).map(|(_, rect)| rect)
}

/// How many: "42", or "42 (30 free)" where some are spoken for, amber
/// when all are.
pub fn amount_text(amount: Amount) -> Rich {
    let all = Rich::from(amount.total.to_string());
    if amount.reserved == 0 {
        return all;
    }
    let free = format!("({} free)", amount.available());
    all.plain(" ").ink(free_ink(amount), &free)
}

/// "30 free" where some are spoken for, else nothing.
fn free_text(amount: Amount) -> Rich {
    match amount.reserved {
        0 => "".into(),
        _ => Rich::inked(format!("{} free", amount.available()), free_ink(amount)),
    }
}

fn free_ink(amount: Amount) -> Ink {
    match amount.available() {
        0 => Ink::Warn,
        _ => Ink::Good,
    }
}

/// The readout drawn, what is under `cursor` brighter.
pub fn readout_elements(
    all: &[ResourceCategory],
    prefs: &ResourcePrefs,
    icons: &ItemIcons,
    bottom: u32,
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let under = cursor.and_then(|at| readout_hit(all, prefs, bottom, at));
    let rows = placed(all, prefs, bottom);
    let header = header_rect();
    let foot = rows.last().map_or(header.bottom(), |(_, r)| r.bottom() + 5);
    let back = Rect::new(LEFT, TOP, WIDTH as i32, foot - TOP);
    let (title, mark) = (
        if prefs.count_owned {
            "All owned"
        } else {
            "Stockpiled"
        },
        if prefs.collapsed { "▼" } else { "▲" },
    );
    let on_options = under == Some(ReadoutHit::Header);
    let words = Rect::new(LEFT + PAD, TOP, options_rect().x - LEFT - PAD - 4, HEADER_H);
    let mut out = vec![
        readout(back),
        label(
            words,
            Align::Left,
            theme::HEADING,
            theme::TEXT_HEADING,
            title_words(title),
        ),
    ];
    out.extend(button(options_rect(), "", Look::Normal, on_options));
    out.extend(sliders(options_rect()));
    let on_collapse = under == Some(ReadoutHit::Collapse);
    out.extend(button(collapse_rect(), mark, Look::Normal, on_collapse));
    if !rows.is_empty() {
        let rule = Rect::new(LEFT + 1, header.bottom(), WIDTH as i32 - 2, 1);
        out.push(filled(rule, theme::EDGE));
    }
    for (row, r) in rows {
        // Only what a click does something on lights up.
        let clicks = matches!(row, ReadoutRow::Item(_) | ReadoutRow::Category(_));
        let hovered = clicks && under == Some(ReadoutHit::Row(row));
        out.extend(row_back(r.inset(4, 0), false, hovered));
        out.extend(row_elements(row, r, all, prefs, icons));
    }
    out
}

/// The sign of the button for what shows: three lines, each with its knob.
fn sliders(r: Rect) -> impl Iterator<Item = UiElement> {
    [(0, 9), (1, 3), (2, 7)]
        .into_iter()
        .flat_map(move |(i, knob)| {
            let (x, y) = (r.x + 6, r.y + 7 + i * 5);
            let line = Rect::new(x, y, r.w as i32 - 12, 1);
            let knob = Rect::new(x + knob, y - 1, 3, 3);
            [line, knob].map(|r| filled(r, theme::TEXT))
        })
}

/// What one row says, in `r`.
fn row_elements(
    row: ReadoutRow,
    r: Rect,
    all: &[ResourceCategory],
    prefs: &ResourcePrefs,
    icons: &ItemIcons,
) -> Vec<UiElement> {
    let inner = r.inset(PAD, 0);
    let words = |x: i32, color, text: &str| {
        let rect = Rect::new(x, r.y, inner.right() - x, ROW_H);
        label(rect, Align::Left, theme::BODY, color, text)
    };
    let counted = |out: &mut Vec<UiElement>, x: i32, name: Rich, amount: Amount| {
        // What there is none of is grey.
        let (name, color) = match amount.total {
            0 => (name.unmarked(), theme::TEXT_OFF),
            _ => (name, theme::TEXT),
        };
        let count = amount.total.to_string();
        let count_w = mono_text_width(&count, theme::BODY) + 4;
        let end = Rect::new(inner.right() - count_w, r.y, count_w, ROW_H);
        // The totals stand under one another; what is free of one is before it.
        let free = free_text(amount);
        let free_w = text_width(&free, theme::SMALL) + 6;
        let before = Rect::new(end.x - free_w, r.y, free_w, ROW_H);
        let start = Rect::new(x, r.y, before.x - x - 2, ROW_H);
        out.push(label(start, Align::Left, theme::BODY, color, name));
        if !free.is_empty() {
            out.push(label(before, Align::Right, theme::SMALL, color, free));
        }
        out.push(label(end, Align::Right, theme::BODY, color, count));
    };
    let icon = |x: i32, item: u16| {
        icons.get(item).map(|sprite| UiElement::Sprite {
            x,
            y: r.y + (ROW_H - ICON as i32) / 2,
            size: ICON,
            sprite,
            tint: None,
        })
    };
    let mut out = Vec::new();
    match row {
        ReadoutRow::Category(group) if prefs.lists(group) => {
            let color = theme::TEXT_HEADING;
            let rect = Rect::new(inner.x, r.y, inner.w as i32, ROW_H);
            out.push(label(rect, Align::Left, theme::SMALL, color, group.name()));
        }
        ReadoutRow::Category(group) => {
            let Some(category) = all.iter().find(|c| c.group == group) else {
                return out;
            };
            // The picture of the kind there is most of.
            let shown = category.rows.iter().filter(|r| prefs.shows(r));
            let most = shown.max_by_key(|r| (prefs.amount(r).total, std::cmp::Reverse(r.item)));
            out.extend(most.and_then(|r| icon(inner.x, r.item)));
            let x = inner.x + ICON as i32 + 8;
            let name = Rich::inked(group.name(), Ink::of_group(group, false));
            counted(&mut out, x, name, category_amount(category, prefs));
        }
        ReadoutRow::Item(id) => {
            let mut kinds = all.iter().flat_map(|c| &c.rows);
            if let Some(kind) = kinds.find(|k| k.item == id) {
                out.extend(icon(inner.x + INDENT, id));
                let x = inner.x + INDENT + ICON as i32 + 8;
                counted(&mut out, x, icons.named(id, &kind.name), prefs.amount(kind));
            }
        }
        ReadoutRow::More(n) => {
            let more = format!("{n} more lines");
            out.push(words(inner.x, theme::TEXT_DIM, &more));
        }
        ReadoutRow::Empty => {
            let none = if prefs.count_owned {
                "Nothing to show"
            } else {
                "Nothing stockpiled"
            };
            out.push(words(inner.x, theme::TEXT_DIM, none));
        }
    }
    out
}

#[cfg(test)]
mod tests;
