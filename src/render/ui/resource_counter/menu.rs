//! The resource readout's menu, beside it: what is counted, whether it
//! shows while someone is possessed, and each category: shown or not, on
//! one line or with a line a kind. A category's name opens the kinds of
//! item in it, a page at a time, each auto (as its category shows), on a
//! line of its own or hidden.

use super::{ItemShown, ResourcePrefs, LEFT, PAD, TOP, WIDTH};
use crate::game::view::{ResourceCategory, ResourceGroup};
use crate::render::ui::widgets::{self, boxed, label, row_back, titled_window, Ink, Look, Rich};
use crate::render::ui::{theme, Align, ItemIcons, Rect, UiElement};

/// The most and the fewest kinds of item an open category shows at once.
const ITEMS_A_PAGE: (usize, usize) = (12, 4);
const MENU_W: i32 = 440;
const MENU_ROW_H: i32 = 30;
/// The box before a category's name that shows or hides it.
const CHECK_W: i32 = 40;
/// The button at a row's right end.
const BUTTON_W: i32 = 118;

/// The menu's state between frames.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceMenu {
    pub open: bool,
    /// The category whose kinds are listed.
    pub expanded: Option<ResourceGroup>,
    /// Which page of them.
    pub page: usize,
    /// How many kinds are on a page.
    items_a_page: usize,
}

impl Default for ResourceMenu {
    fn default() -> Self {
        Self {
            open: false,
            expanded: None,
            page: 0,
            items_a_page: ITEMS_A_PAGE.0,
        }
    }
}

impl ResourceMenu {
    /// List as many kinds a page as keep the menu above `bottom`.
    pub fn fit(&mut self, bottom: u32) {
        // Two settings, the categories and the button to the next page.
        let rest = panel_rect(3 + ResourceGroup::ALL.len()).bottom();
        let room = (bottom as i32 - rest) / MENU_ROW_H;
        self.items_a_page = (room.max(0) as usize).clamp(ITEMS_A_PAGE.1, ITEMS_A_PAGE.0);
    }
}

/// A row of the menu, or a part of one that is clicked on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceMenuRow {
    /// The menu itself, on no row: a click there does nothing.
    Panel,
    /// The title bar's close button.
    Close,
    /// Stockpiled or everything owned.
    Count,
    /// Shown while someone is possessed or not.
    Possessed,
    /// A category's name: lists its kinds, or closes the list.
    Category(ResourceGroup),
    /// The box before it: shows or hides it.
    Check(ResourceGroup),
    /// The button after it: one line for it all, or one a kind.
    Lines(ResourceGroup),
    /// A kind of item, by id.
    Item(u16),
    /// The next page (of this many) of the open category.
    Page(usize),
}

/// The rows, top to bottom (a category's box and button are part of its
/// row).
pub fn menu_rows(all: &[ResourceCategory], menu: &ResourceMenu) -> Vec<ResourceMenuRow> {
    use ResourceMenuRow as R;
    let mut out = vec![R::Count, R::Possessed];
    for category in all {
        out.push(R::Category(category.group));
        if menu.expanded != Some(category.group) {
            continue;
        }
        let pages = category.rows.len().div_ceil(menu.items_a_page).max(1);
        let kinds = category
            .rows
            .iter()
            .skip(menu.page % pages * menu.items_a_page);
        out.extend(kinds.take(menu.items_a_page).map(|r| R::Item(r.item)));
        if pages > 1 {
            out.push(R::Page(pages));
        }
    }
    out
}

/// The whole menu with `rows` rows.
fn panel_rect(rows: usize) -> Rect {
    let h = theme::TITLE_H + 2 * 8 + rows as i32 * MENU_ROW_H;
    Rect::new(LEFT + WIDTH as i32 + 8, TOP, MENU_W, h)
}

pub(super) fn row_rect(i: usize) -> Rect {
    let panel = panel_rect(0);
    let y = TOP + theme::TITLE_H + 8 + i as i32 * MENU_ROW_H;
    Rect::new(panel.x + 6, y, MENU_W - 12, MENU_ROW_H)
}

/// The button at the right end of row `r`.
fn button_rect(r: Rect) -> Rect {
    Rect::new(r.right() - BUTTON_W - 4, r.y + 2, BUTTON_W, MENU_ROW_H - 4)
}

/// What of the open menu is at pixel `(x, y)`.
pub fn menu_hit(
    all: &[ResourceCategory],
    menu: &ResourceMenu,
    (x, y): (i32, i32),
) -> Option<ResourceMenuRow> {
    let rows = menu_rows(all, menu);
    let panel = panel_rect(rows.len());
    if !menu.open || !panel.contains(x, y) {
        return None;
    }
    if widgets::close_button(panel).contains(x, y) {
        return Some(ResourceMenuRow::Close);
    }
    let mut boxed = rows.into_iter().enumerate();
    let on = boxed.find(|(i, _)| row_rect(*i).contains(x, y));
    let Some((i, row)) = on else {
        return Some(ResourceMenuRow::Panel);
    };
    let r = row_rect(i);
    Some(match row {
        ResourceMenuRow::Category(g) if x < r.x + CHECK_W => ResourceMenuRow::Check(g),
        ResourceMenuRow::Category(g) if button_rect(r).contains(x, y) => ResourceMenuRow::Lines(g),
        row => row,
    })
}

/// What `row` says, what the button at its right end says and whether that
/// is lit, and how far in it starts.
fn describe(
    row: ResourceMenuRow,
    all: &[ResourceCategory],
    prefs: &ResourcePrefs,
    menu: &ResourceMenu,
    icons: &ItemIcons,
) -> (Rich, &'static str, bool, i32) {
    use ResourceMenuRow as R;
    match row {
        R::Count if prefs.count_owned => ("Count".into(), "all owned", false, 0),
        R::Count => ("Count".into(), "stockpiled", false, 0),
        R::Possessed => {
            let on = prefs.show_possessed;
            let word = if on { "shown" } else { "hidden" };
            ("While controlling someone".into(), word, on, 0)
        }
        R::Category(g) => {
            let mark = if menu.expanded == Some(g) {
                "▲"
            } else {
                "▼"
            };
            let word = if prefs.lists(g) {
                "a line each"
            } else {
                "one line"
            };
            (
                Rich::inked(g.name(), Ink::of_group(g, false)).plain(&format!("  {mark}")),
                word,
                prefs.lists(g),
                CHECK_W,
            )
        }
        R::Item(id) => {
            let mut kinds = all.iter().flat_map(|c| c.rows.iter().map(|k| (c.group, k)));
            let found = kinds.find(|(_, k)| k.item == id);
            let name = found.map(|(group, k)| icons.named_in(group, id, &k.name));
            let (word, on) = match prefs.item(id) {
                ItemShown::Auto => ("auto", false),
                ItemShown::Pinned => ("own line", true),
                ItemShown::Hidden => ("hidden", false),
            };
            (name.unwrap_or_default(), word, on, CHECK_W + 14)
        }
        R::Page(pages) => {
            let page = menu.page % pages + 1;
            let words = format!("Page {page} of {pages}");
            (words.into(), "next page", false, CHECK_W + 14)
        }
        R::Panel | R::Close | R::Check(_) | R::Lines(_) => (Rich::default(), "", false, 0),
    }
}

/// The menu drawn while it is open, what is under `cursor` brighter.
pub fn menu_elements(
    all: &[ResourceCategory],
    prefs: &ResourcePrefs,
    menu: &ResourceMenu,
    icons: &ItemIcons,
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    if !menu.open {
        return Vec::new();
    }
    let rows = menu_rows(all, menu);
    let under = cursor.and_then(|at| menu_hit(all, menu, at));
    let mut out = titled_window(
        panel_rect(rows.len()),
        crate::render::ui::Dept::Cargo,
        "Resources shown",
        cursor,
    );
    for (i, row) in rows.into_iter().enumerate() {
        let r = row_rect(i);
        let end = button_rect(r);
        let (words, value, on, inset) = describe(row, all, prefs, menu, icons);
        // A category's button is its own; elsewhere the row is one.
        let on_button = match row {
            ResourceMenuRow::Category(g) => under == Some(ResourceMenuRow::Lines(g)),
            row => under == Some(row),
        };
        out.extend(row_back(r.inset(0, 1), false, under == Some(row)));
        let mut color = theme::TEXT;
        if let ResourceMenuRow::Category(g) = row {
            let shown = !prefs.hidden_categories.contains(&g);
            let hovered = under == Some(ResourceMenuRow::Check(g));
            let (fill, edge, _) = Look::on(shown).colors(hovered);
            let check = Rect::new(r.x + PAD - 2, r.y + 6, 18, 18);
            out.push(boxed(check, fill, edge));
            if shown {
                let side = check.inset(5, 5);
                out.push(boxed(side, theme::TEXT, theme::TEXT));
            } else {
                color = theme::TEXT_OFF;
            }
        }
        if matches!(row, ResourceMenuRow::Item(id) if prefs.item(id) == ItemShown::Hidden) {
            color = theme::TEXT_OFF;
        }
        let words = match color {
            theme::TEXT_OFF => words.unmarked(),
            _ => words,
        };
        let x = r.x + inset.max(PAD - 2);
        let name = Rect::new(x, r.y, end.x - x - 8, MENU_ROW_H);
        out.push(label(name, Align::Left, theme::BODY, color, words));
        let (fill, edge, color) = Look::on(on).colors(on_button);
        out.push(boxed(end, fill, edge));
        out.push(label(end, Align::Centre, theme::SMALL, color, value));
    }
    out
}
