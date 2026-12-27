//! What the mouse on a line of the readout shows: a category's kinds, most
//! first, or where one kind stands.

use super::{amount_text, readout_hit, readout_rect, ItemShown};
use super::{ReadoutHit, ReadoutRow, ResourcePrefs, LEFT, WIDTH};
use crate::game::crafting::grade;
use crate::game::view::{ResourceCategory, ResourceRow};
use crate::render::ui::widgets::{Ink, Rich, Tooltip};
use crate::render::ui::{ItemIcons, UiElement};

/// The breakdown for the line under `cursor`, beside the readout in a
/// window of `win`; nothing off its lines.
pub fn readout_tooltip(
    all: &[ResourceCategory],
    prefs: &ResourcePrefs,
    icons: &ItemIcons,
    bottom: u32,
    cursor: Option<(i32, i32)>,
    win: (u32, u32),
) -> Vec<UiElement> {
    let hit = cursor.and_then(|at| readout_hit(all, prefs, bottom, at));
    let Some(ReadoutHit::Row(row)) = hit else {
        return Vec::new();
    };
    let tip = match row {
        ReadoutRow::Category(group) => all
            .iter()
            .find(|c| c.group == group)
            .map(|c| of_category(c, prefs, icons)),
        ReadoutRow::Item(id) => {
            let mut kinds = all.iter().flat_map(|c| &c.rows);
            kinds
                .find(|r| r.item == id)
                .map(|r| of_kind(r, prefs, icons))
        }
        ReadoutRow::More(_) | ReadoutRow::Empty => None,
    };
    let (Some(tip), Some(r)) = (tip, readout_rect(all, prefs, bottom, row)) else {
        return Vec::new();
    };
    tip.elements((LEFT + WIDTH as i32 + 8, r.y - 8), win)
}

/// Every kind of `category` there is some of, most first.
fn of_category(category: &ResourceCategory, prefs: &ResourcePrefs, icons: &ItemIcons) -> Tooltip {
    let some =
        |r: &&ResourceRow| prefs.amount(r).total > 0 && prefs.item(r.item) != ItemShown::Hidden;
    let mut kinds: Vec<&ResourceRow> = category.rows.iter().filter(some).collect();
    kinds.sort_by_key(|r| (std::cmp::Reverse(prefs.amount(r).total), r.item));
    let row = |r: &ResourceRow| {
        (
            icons.named_in(category.group, r.item, &r.name),
            amount_text(prefs.amount(r)),
        )
    };
    let rows = kinds.into_iter().map(row).collect();
    let note = if prefs.lists(category.group) {
        "Click: one line for all of them"
    } else {
        "Click: a line for each"
    };
    Tooltip {
        title: Rich::inked(category.group.name(), Ink::of_group(category.group, false)),
        rows,
        note: note.to_string(),
    }
}

/// Where one kind stands, and how good what there is of it is.
fn of_kind(kind: &ResourceRow, prefs: &ResourcePrefs, icons: &ItemIcons) -> Tooltip {
    let row = |name: &str, n: Rich| (Rich::from(name), n);
    let count = |n: u32| Rich::from(n.to_string());
    let held = match kind.owned.reserved {
        0 => count(0),
        n => Rich::inked(n.to_string(), Ink::Warn),
    };
    let mut rows = vec![
        row("In stockpiles", count(kind.stockpiled.total)),
        row("Owned in all", count(kind.owned.total)),
        row("Spoken for", held),
    ];
    // The best first, of what the readout counts.
    for &(grade, stockpiled, owned) in kind.grades.iter().rev() {
        let amount = if prefs.count_owned { owned } else { stockpiled };
        if amount.total > 0 {
            let name = format!("Grade {grade}, {}", grade::word(grade));
            rows.push(row(&name, amount_text(amount)));
        }
    }
    Tooltip {
        title: icons.named(kind.item, &kind.name),
        rows,
        note: "Click: show the nearest".to_string(),
    }
}
