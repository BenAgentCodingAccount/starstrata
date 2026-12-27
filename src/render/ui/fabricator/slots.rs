//! What the chosen thing is made of: a card for each slot with what goes in,
//! and below them what there is for the one picked.

use super::{FabHit, FabWindow, HEAD_H};
use crate::game::fabricator::Pick;
use crate::game::view::{FabRecipe, FabSlot};
use crate::render::ui::choice_table::{choice_table, ranked_line, TableHit};
use crate::render::ui::sheet::Sheet;
use crate::render::ui::widgets::{boxed, heading};
use crate::render::ui::{theme, Align, ItemIcons, Rect, UiElement};

const CARD_H: i32 = 56;
/// This many cards in a row at most.
const ACROSS: usize = 3;
const RANKED_ROW: i32 = 28;

pub(super) fn draw(
    sheet: &mut Sheet<FabHit>,
    r: Rect,
    (of, recipe): (&FabWindow, &FabRecipe),
    icons: &ItemIcons,
) {
    let mut y = r.y;
    for (row, cards) in recipe.slots.chunks(ACROSS).enumerate() {
        let across = cards.len() as i32;
        let each = (r.w as i32 - (across - 1) * theme::GAP) / across;
        for (i, slot) in cards.iter().enumerate() {
            let x = r.x + i as i32 * (each + theme::GAP);
            let place = row * ACROSS + i;
            let at = Rect::new(x, y, each, CARD_H);
            card(sheet, at, (of, slot, place), icons);
        }
        y += CARD_H + theme::GAP;
    }
    let below = Rect::new(r.x, y + 4, r.w as i32, r.bottom() - y - 4);
    let head = Rect {
        h: HEAD_H as u32,
        ..below
    };
    let table = Rect::new(r.x, head.bottom(), r.w as i32, below.h as i32 - HEAD_H);
    let Some(slot) = recipe.slots.get(of.slot) else {
        return;
    };
    if let Some(ranked) = &of.ranked {
        let words = format!("{} of what is kept, the first there is", slot.name);
        sheet.ui.extend(heading(head, &words));
        for (i, kind) in ranked.iter().enumerate() {
            let row = Rect::new(table.x, table.y + i as i32 * RANKED_ROW, table.w as i32, 26);
            if row.bottom() > table.bottom() {
                break;
            }
            let up = kind.place.filter(|&p| p > 0);
            let does = (
                FabHit::Toggle(kind.item),
                up.map(|_| FabHit::Raise(kind.item)),
            );
            ranked_line(sheet, row, (&kind.name, kind.have, kind.place), does);
        }
        if ranked.is_empty() {
            let row = Rect {
                h: HEAD_H as u32,
                ..table
            };
            let words = "Nothing to choose here: every one is alike";
            sheet.note(row, Align::Left, theme::TEXT_DIM, words);
        }
        return;
    }
    if !slot.which {
        let words = "Nothing to choose here: every one is alike";
        sheet.note(head, Align::Left, theme::TEXT_DIM, words);
        return;
    }
    let words = match slot.exact {
        Some(_) => slot.name.clone(),
        None => format!("{}: {}", slot.name, slot.asks),
    };
    sheet.ui.extend(heading(head, &words));
    let chosen = of.picks.get(of.slot).and_then(|(pick, _)| match *pick {
        Pick::This(ware) => Some(TableHit::Take(ware)),
        Pick::Any(_) => None,
    });
    if let Some(choices) = &of.choices {
        let state = (icons, chosen, of.table);
        choice_table(sheet, table, choices, state, FabHit::Table);
    }
}

/// Slot `place`: what it is and how many it takes over what goes in.
fn card(
    sheet: &mut Sheet<FabHit>,
    r: Rect,
    (of, slot, place): (&FabWindow, &FabSlot, usize),
    icons: &ItemIcons,
) {
    let edge = match (place == of.slot && slot.which, sheet.hovers(r)) {
        (true, _) => theme::ACCENT_EDGE,
        (false, true) => theme::WINDOW_EDGE,
        (false, false) => theme::EDGE,
    };
    sheet.ui.push(boxed(r, theme::WELL, edge));
    sheet.spot(r, FabHit::Slot(place));
    let Some((pick, name)) = of.picks.get(place) else {
        return;
    };
    if let Some(sprite) = icons.get(pick.item()) {
        sheet.ui.push(UiElement::Sprite {
            x: r.x + 8,
            y: r.y + 12,
            size: 32,
            sprite,
            tint: None,
        });
    }
    let words = Rect::new(r.x + 48, r.y + 6, r.w as i32 - 56, 22);
    let what = format!("{} ×{}", slot.name, slot.count);
    sheet.note(words, Align::Left, theme::TEXT_HEADING, what);
    let below = Rect {
        y: r.y + 28,
        ..words
    };
    // What there is of an exact thing shows here, as it has no table.
    let have = slot.exact.filter(|_| !slot.which).map(|e| e.1);
    let short = have.is_some_and(|n| n < u32::from(slot.count));
    let color = if short { theme::WARN } else { theme::TEXT };
    let name = match have {
        Some(n) if slot.name == *name => format!("{n} there"),
        Some(n) => format!("{name} ({n})"),
        None => name.clone(),
    };
    sheet.say(below, Align::Left, color, name);
}
