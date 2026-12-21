//! The resource readout down the window's left edge: a header (what is
//! counted; its button collapses the rest), then each category with the
//! kinds of item in it and how many there are, and how many are free where
//! some are spoken for ([`crate::game::view::ResourceRow`]). Its menu
//! ([`menu`]) picks what shows ([`ResourcePrefs`]). Laid out, drawn and
//! hit-tested here; what a click does is the window game's.

mod menu;
mod prefs;

pub use menu::{menu_elements, menu_hit, menu_rows, ResourceMenu, ResourceMenuRow, ITEMS_A_PAGE};
pub use prefs::{ItemShown, ResourcePrefs};

use super::{filled, line, Rect, UiElement};
use crate::game::defs::StockpileFilter;
use crate::game::view::{Amount, ResourceCategory};

/// The readout's left edge, and its top: under the F5 legend.
const LEFT: i32 = 10;
const TOP: i32 = 40;
/// The readout's width.
const WIDTH: u32 = 250;
const HEADER_H: i32 = 24;
const ROW_H: i32 = 18;
const PAD: i32 = 8;
/// The header's collapse button, at its right end.
const COLLAPSE_W: i32 = 26;
/// About how wide a character of the rows' text is.
const CHAR_W: i32 = 7;
const TEXT_SIZE: u32 = 1200;
const TEXT: (u8, u8, u8, u8) = (230, 235, 255, 255);
const DIM: (u8, u8, u8, u8) = (150, 160, 185, 255);
const HEADER: (u8, u8, u8, u8) = (24, 28, 40, 225);
const BACK: (u8, u8, u8, u8) = (18, 22, 34, 190);
const HOVER: (u8, u8, u8, u8) = (58, 64, 86, 240);

/// A row of the readout under its header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadoutRow {
    Category(StockpileFilter),
    /// A kind of item, by id.
    Item(u16),
    /// This many more kinds did not fit.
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
        if prefs.hidden_categories.contains(&category.filter) {
            continue;
        }
        let mut shown = category.rows.iter().filter(|r| prefs.shows(r)).peekable();
        if shown.peek().is_some() {
            out.push(ReadoutRow::Category(category.filter));
            out.extend(shown.map(|r| ReadoutRow::Item(r.item)));
        }
    }
    if out.is_empty() {
        out.push(ReadoutRow::Empty);
    }
    out
}

/// The header's box.
fn header_rect() -> Rect {
    Rect {
        x: LEFT,
        y: TOP,
        w: WIDTH,
        h: HEADER_H as u32,
    }
}

/// The header's collapse button.
fn collapse_rect() -> Rect {
    let header = header_rect();
    Rect {
        x: header.right() - COLLAPSE_W,
        w: COLLAPSE_W as u32,
        ..header
    }
}

/// The rows with their boxes, down to `bottom`: what does not fit is
/// counted in the last.
fn placed(all: &[ResourceCategory], prefs: &ResourcePrefs, bottom: u32) -> Vec<(ReadoutRow, Rect)> {
    let mut rows = readout_rows(all, prefs);
    let first = TOP + HEADER_H;
    let room = ((bottom as i32 - first) / ROW_H).max(1) as usize;
    if rows.len() > room {
        let left_out = rows.split_off(room - 1);
        let kinds = left_out.iter().filter(|r| matches!(r, ReadoutRow::Item(_)));
        rows.push(ReadoutRow::More(kinds.count()));
    }
    let boxed = |(i, row)| {
        let rect = Rect {
            x: LEFT,
            y: first + i as i32 * ROW_H,
            w: WIDTH,
            h: ROW_H as u32,
        };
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

/// How many: "42", or "42 (30 free)" where some are spoken for.
pub fn amount_text(amount: Amount) -> String {
    if amount.reserved == 0 {
        amount.total.to_string()
    } else {
        format!("{} ({} free)", amount.total, amount.available())
    }
}

/// The readout drawn, what is under `cursor` brighter.
pub fn readout_elements(
    all: &[ResourceCategory],
    prefs: &ResourcePrefs,
    bottom: u32,
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let under = cursor.and_then(|at| readout_hit(all, prefs, bottom, at));
    let lit = |hit, fill| if under == Some(hit) { HOVER } else { fill };
    let (header, button) = (header_rect(), collapse_rect());
    let title = if prefs.count_owned {
        "All owned"
    } else {
        "Stockpiled"
    };
    let mark = if prefs.collapsed { "+" } else { "-" };
    let mut out = vec![
        filled(header, lit(ReadoutHit::Header, HEADER)),
        filled(button, lit(ReadoutHit::Collapse, HEADER)),
        line((header.x + PAD, header.y + 5), 1300, TEXT, title),
        line((button.x + 9, button.y + 5), 1300, TEXT, mark),
    ];
    for (row, r) in placed(all, prefs, bottom) {
        // Only what a click does something on lights up.
        let clicks = matches!(row, ReadoutRow::Item(_));
        let fill = if clicks {
            lit(ReadoutHit::Row(row), BACK)
        } else {
            BACK
        };
        out.push(filled(r, fill));
        let y = r.y + 2;
        match row {
            ReadoutRow::Category(filter) => {
                let name = all.iter().find(|c| c.filter == filter).map(|c| &c.name[..]);
                let name = name.unwrap_or_default();
                out.push(line((r.x + PAD, y), TEXT_SIZE, DIM, name));
            }
            ReadoutRow::Item(id) => {
                let kinds = all.iter().flat_map(|c| &c.rows);
                let Some(kind) = kinds.into_iter().find(|k| k.item == id) else {
                    continue;
                };
                let amount = prefs.amount(kind);
                let color = if amount.available() == 0 { DIM } else { TEXT };
                let count = amount_text(amount);
                let count_x = r.right() - PAD - count.len() as i32 * CHAR_W;
                out.push(line((r.x + 2 * PAD, y), TEXT_SIZE, color, &kind.name));
                out.push(line((count_x, y), TEXT_SIZE, color, &count));
            }
            ReadoutRow::More(n) => {
                let more = format!("{n} more kinds");
                out.push(line((r.x + PAD, y), TEXT_SIZE, DIM, &more));
            }
            ReadoutRow::Empty => {
                let none = if prefs.count_owned {
                    "Nothing to show"
                } else {
                    "Nothing stockpiled"
                };
                out.push(line((r.x + PAD, y), TEXT_SIZE, DIM, none));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;
