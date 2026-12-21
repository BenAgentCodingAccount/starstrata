//! The resource readout's menu, beside it: what is counted, whether it
//! shows while someone is possessed, and each category, shown or not. A
//! category's name opens the kinds of item in it, a page at a time, each
//! auto (shown while there is some), pinned or hidden.

use super::{ItemShown, ResourcePrefs, DIM, HOVER, LEFT, PAD, TEXT, TEXT_SIZE, TOP, WIDTH};
use crate::game::defs::StockpileFilter;
use crate::game::view::ResourceCategory;
use crate::render::ui::{filled, line, Rect, UiElement};

/// How many kinds of item an open category shows at once.
pub const ITEMS_A_PAGE: usize = 12;
const MENU_W: u32 = 260;
const MENU_ROW_H: i32 = 20;
/// The box before a category's name that shows or hides it.
const CHECK_W: i32 = 40;
const CHAR_W: i32 = 7;
const FILL: (u8, u8, u8, u8) = (18, 22, 34, 235);

/// The menu's state between frames.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ResourceMenu {
    pub open: bool,
    /// The category whose kinds are listed.
    pub expanded: Option<StockpileFilter>,
    /// Which page of them.
    pub page: usize,
}

/// A row of the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceMenuRow {
    Title,
    /// Stockpiled or everything owned.
    Count,
    /// Shown while someone is possessed or not.
    Possessed,
    /// A category's name: lists its kinds, or closes the list.
    Category(StockpileFilter),
    /// The box before it: shows or hides it.
    Check(StockpileFilter),
    /// A kind of item, by id.
    Item(u16),
    /// The next page (of this many) of the open category.
    Page(usize),
}

/// The rows, top to bottom (a category's box is part of its row).
pub fn menu_rows(all: &[ResourceCategory], menu: &ResourceMenu) -> Vec<ResourceMenuRow> {
    use ResourceMenuRow as R;
    let mut out = vec![R::Title, R::Count, R::Possessed];
    for category in all {
        out.push(R::Category(category.filter));
        if menu.expanded != Some(category.filter) {
            continue;
        }
        let pages = category.rows.len().div_ceil(ITEMS_A_PAGE).max(1);
        let kinds = category.rows.iter().skip(menu.page % pages * ITEMS_A_PAGE);
        out.extend(kinds.take(ITEMS_A_PAGE).map(|r| R::Item(r.item)));
        if pages > 1 {
            out.push(R::Page(pages));
        }
    }
    out
}

pub(super) fn row_rect(i: usize) -> Rect {
    Rect {
        x: LEFT + WIDTH as i32 + 6,
        y: TOP + i as i32 * MENU_ROW_H,
        w: MENU_W,
        h: MENU_ROW_H as u32,
    }
}

/// The row of the open menu at pixel `(x, y)`.
pub fn menu_hit(
    all: &[ResourceCategory],
    menu: &ResourceMenu,
    (x, y): (i32, i32),
) -> Option<ResourceMenuRow> {
    let rows = menu_rows(all, menu).into_iter().enumerate();
    let (row, r) = rows
        .map(|(i, row)| (row, row_rect(i)))
        .find(|(_, r)| menu.open && r.contains(x, y))?;
    Some(match row {
        ResourceMenuRow::Category(f) if x < r.x + CHECK_W => ResourceMenuRow::Check(f),
        row => row,
    })
}

/// What `row` says, and at its right end; whether it is dimmed, and how
/// far in it starts.
fn describe(
    row: ResourceMenuRow,
    all: &[ResourceCategory],
    prefs: &ResourcePrefs,
    menu: &ResourceMenu,
) -> (String, &'static str, bool, i32) {
    use ResourceMenuRow as R;
    match row {
        R::Title => ("Resources shown".into(), "x", false, 0),
        R::Count if prefs.count_owned => ("Count".into(), "all owned", false, 0),
        R::Count => ("Count".into(), "stockpiled", false, 0),
        R::Possessed if prefs.show_possessed => ("While possessing".into(), "shown", false, 0),
        R::Possessed => ("While possessing".into(), "hidden", false, 0),
        R::Category(f) | R::Check(f) => {
            let name = all.iter().find(|c| c.filter == f).map(|c| c.name.clone());
            let open = if menu.expanded == Some(f) { "-" } else { "+" };
            let hidden = prefs.hidden_categories.contains(&f);
            (name.unwrap_or_default(), open, hidden, CHECK_W - PAD)
        }
        R::Item(id) => {
            let mut kinds = all.iter().flat_map(|c| &c.rows);
            let name = kinds.find(|k| k.item == id).map(|k| k.name.clone());
            let shown = prefs.item(id);
            let word = match shown {
                ItemShown::Auto => "auto",
                ItemShown::Pinned => "pinned",
                ItemShown::Hidden => "hidden",
            };
            let hidden = shown == ItemShown::Hidden;
            (name.unwrap_or_default(), word, hidden, CHECK_W)
        }
        R::Page(pages) => {
            let page = menu.page % pages + 1;
            (format!("Page {page} of {pages}"), "next", false, CHECK_W)
        }
    }
}

/// The menu drawn while it is open, the row under `cursor` brighter.
pub fn menu_elements(
    all: &[ResourceCategory],
    prefs: &ResourcePrefs,
    menu: &ResourceMenu,
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    if !menu.open {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (i, row) in menu_rows(all, menu).into_iter().enumerate() {
        let r = row_rect(i);
        let on = cursor.is_some_and(|(x, y)| r.contains(x, y));
        out.push(filled(r, if on { HOVER } else { FILL }));
        let (label, right, dim, inset) = describe(row, all, prefs, menu);
        let color = if dim { DIM } else { TEXT };
        let y = r.y + 3;
        if let ResourceMenuRow::Category(f) = row {
            let shown = !prefs.hidden_categories.contains(&f);
            let check = if shown { "[x]" } else { "[ ]" };
            out.push(line((r.x + PAD, y), TEXT_SIZE, color, check));
        }
        out.push(line((r.x + PAD + inset, y), TEXT_SIZE, color, &label));
        let right_x = r.right() - PAD - right.len() as i32 * CHAR_W;
        out.push(line((right_x, y), TEXT_SIZE, DIM, right));
    }
    out
}
