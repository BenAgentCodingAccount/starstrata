//! The window that asks what to build a thing of: a card for each material
//! and component there is a choice of, a table of all there is for the one
//! picked, and at the right what the thing comes to.

use super::activity::wrap;
use super::choice_table::{choice_table, TableHit, TableState};
use super::sheet::Sheet;
use super::widgets::{self, boxed, heading, titled_window, Look};
use super::{theme, Align, ItemIcons, Rect, UiElement};
use crate::game::view::{BuildSlot, Choices, Outcome};

const W: i32 = 900;
const H: i32 = 440;
const RESULT_W: i32 = 232;
const CARD_H: i32 = 52;
/// The free camera's bar and crew along the bottom.
const BAR_H: i32 = 2 * (theme::BUTTON_H + theme::GAP) + theme::SCREEN_MARGIN;
const HEAD_H: i32 = 26;
const LINE: i32 = 22;

/// What a click on the window does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaterialHit {
    Outside,
    /// The window, on nothing that does anything.
    Panel,
    Close,
    /// Choose for this slot.
    Slot(usize),
    Table(TableHit),
    /// Build it of what is chosen.
    Build,
}

/// What goes into one slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterialSlot {
    pub slot: BuildSlot,
    /// The kind of what goes in, and what it is called.
    pub item: u16,
    pub name: String,
    /// How many it takes for all that is built, and how many there are.
    pub need: u32,
    pub have: u32,
    /// It is still to be made.
    pub coming: bool,
}

impl MaterialSlot {
    fn is_short(&self) -> bool {
        !self.coming && self.have < self.need
    }
}

/// All that the window shows.
#[derive(Debug, Clone)]
pub struct MaterialWindow {
    /// What is built: "5 Walls".
    pub title: String,
    pub slots: Vec<MaterialSlot>,
    /// The one there is a table for.
    pub slot: usize,
    pub choices: Option<Choices>,
    pub chosen: Option<TableHit>,
    pub table: TableState,
    pub outcomes: Vec<Outcome>,
    /// What the button says that takes it.
    pub button: &'static str,
    /// Where on the screen it is built: the window keeps clear of it.
    pub place: Option<(i32, i32)>,
}

/// How many of `cards` stand in a row.
fn across(cards: usize) -> usize {
    match cards {
        4 => 2,
        _ => 3,
    }
}

/// The window's box: in the corner away from `place`.
fn panel((w, h): (u32, u32), place: Option<(i32, i32)>, cards: usize) -> Rect {
    let (w, h) = (w as i32, h as i32);
    let edge = theme::SCREEN_MARGIN;
    let rows = cards.div_ceil(across(cards)).max(1) as i32;
    let high = (H + (rows - 1) * (CARD_H + theme::GAP)).min(h - BAR_H - edge);
    let wide = W.min(w - 2 * edge);
    let Some((x, y)) = place else {
        return Rect::new((w - wide) / 2, (h - high) / 2, wide, high);
    };
    let left = if x < w / 2 { w - edge - wide } else { edge };
    let top = if y < h / 2 { h - BAR_H - high } else { edge };
    Rect::new(left, top, wide, high)
}

/// The window drawn, and what a click where does.
pub fn material_sheet(
    of: &MaterialWindow,
    icons: &ItemIcons,
    win: (u32, u32),
    cursor: Option<(i32, i32)>,
) -> Sheet<MaterialHit> {
    let asked = || of.slots.iter().enumerate().filter(|(_, s)| s.slot.which);
    let r = panel(win, of.place, asked().count());
    let mut sheet = Sheet::new(cursor);
    sheet.ui = titled_window(r, crate::render::ui::Dept::Engineering, &of.title, cursor);
    sheet.spot(r, MaterialHit::Panel);
    sheet.spot(widgets::close_button(r), MaterialHit::Close);
    let top = r.y + theme::TITLE_H + 8;
    let deep = r.bottom() - theme::PAD - top;
    let right = r.right() - theme::PAD - RESULT_W;
    let left = r.x + theme::PAD;
    let middle = Rect::new(left, top, right - theme::PAD - left, deep);
    let mut y = middle.y;
    let cards: Vec<_> = asked().collect();
    for row in cards.chunks(across(cards.len())) {
        let n = row.len() as i32;
        let each = (middle.w as i32 - (n - 1) * theme::GAP) / n;
        for (i, &(place, slot)) in row.iter().enumerate() {
            let x = middle.x + i as i32 * (each + theme::GAP);
            let at = Rect::new(x, y, each, CARD_H);
            card(&mut sheet, at, (slot, place, place == of.slot), icons);
        }
        y += CARD_H + theme::GAP;
    }
    if let Some((slot, choices)) = of.slots.get(of.slot).zip(of.choices.as_ref()) {
        let words = match slot.slot.part {
            true => slot.slot.name.clone(),
            false => format!("{}: {}", slot.slot.name, slot.slot.asks),
        };
        let head = Rect::new(middle.x, y, middle.w as i32, HEAD_H);
        sheet.ui.extend(heading(head, &words));
        let table = Rect::new(
            middle.x,
            head.bottom(),
            middle.w as i32,
            middle.bottom() - head.bottom(),
        );
        let state = (icons, of.chosen, of.table);
        choice_table(&mut sheet, table, choices, state, MaterialHit::Table);
    }
    result(&mut sheet, Rect::new(right, top, RESULT_W, deep), of);
    sheet
}

/// One slot: what it is over what goes in, and how many of how many.
fn card(
    sheet: &mut Sheet<MaterialHit>,
    r: Rect,
    (of, place, on): (&MaterialSlot, usize, bool),
    icons: &ItemIcons,
) {
    let edge = match (on, sheet.hovers(r)) {
        (true, _) => theme::ACCENT_EDGE,
        (false, true) => theme::WINDOW_EDGE,
        (false, false) => theme::EDGE,
    };
    sheet.ui.push(boxed(r, theme::WELL, edge));
    sheet.spot(r, MaterialHit::Slot(place));
    if let Some(sprite) = icons.get(of.item) {
        sheet.ui.push(UiElement::Sprite {
            x: r.x + 8,
            y: r.y + 10,
            size: 32,
            sprite,
            tint: None,
        });
    }
    let words = Rect::new(r.x + 48, r.y + 5, r.w as i32 - 56, 20);
    sheet.note(words, Align::Left, theme::TEXT_HEADING, &*of.slot.name);
    let color = match of.is_short() {
        true => theme::WARN,
        false => theme::TEXT_DIM,
    };
    let much = match of.coming {
        true => "to make".to_string(),
        // One of a kind is there or it is not.
        false if of.need == 0 || (of.need == 1 && !of.is_short()) => String::new(),
        false => format!("{} of {}", of.have.min(of.need), of.need),
    };
    let below = Rect {
        y: r.y + 26,
        ..words
    };
    // A component's name takes all of the first line.
    let beside = if of.slot.part { below } else { words };
    sheet.note(beside, Align::Right, color, much);
    sheet.say(below, Align::Left, theme::TEXT, &*of.name);
}

/// What it comes to, what else it takes, and the button that takes it.
fn result(sheet: &mut Sheet<MaterialHit>, r: Rect, of: &MaterialWindow) {
    let line = |y: i32, h: i32| Rect::new(r.x, y, r.w as i32, h);
    let mut y = r.y;
    if !of.outcomes.is_empty() {
        sheet
            .ui
            .extend(heading(line(y, HEAD_H), "What it comes to"));
        y += HEAD_H;
    }
    for outcome in &of.outcomes {
        let row = line(y, LINE);
        sheet.note(row, Align::Left, theme::TEXT, &*outcome.name);
        let color = match outcome.is_better() {
            Some(true) => theme::GOOD,
            Some(false) => theme::BAD,
            None => theme::TEXT_DIM,
        };
        let change = outcome.change();
        let words = match (outcome.value, change) {
            (Some(n), Some(change)) => format!("{n}  {change}"),
            (Some(n), None) => n.to_string(),
            (None, Some(change)) => change,
            (None, None) => "normal".to_string(),
        };
        sheet.note(row, Align::Right, color, words);
        y += LINE;
    }
    let rest: Vec<&MaterialSlot> = of.slots.iter().filter(|s| !s.slot.which).collect();
    if !rest.is_empty() {
        y += 6;
        sheet.ui.extend(heading(line(y, HEAD_H), "And"));
        y += HEAD_H;
    }
    for slot in rest {
        let row = line(y, LINE);
        let short = slot.is_short();
        let color = if short { theme::WARN } else { theme::TEXT };
        let words = format!("{} {}", slot.need, slot.name);
        sheet.note(row, Align::Left, color, words);
        let have = format!("have {}", slot.have);
        sheet.note(row, Align::Right, color, have);
        y += LINE;
    }
    let button = Rect::new(r.x, r.bottom() - 36, r.w as i32, 36);
    let short = of.slots.iter().any(MaterialSlot::is_short);
    if short {
        let words = "There is too little: the rest waits until there is more.";
        let lines = wrap(words, theme::SMALL, r.w as i32 - 4);
        let mut y = button.y - 8 - lines.len() as i32 * 18;
        for words in lines {
            sheet.note(line(y, 18), Align::Left, theme::WARN, words);
            y += 18;
        }
    }
    let word = format!("{} (Enter)", of.button);
    sheet.button(button, &word, Look::On, Some(MaterialHit::Build));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_keeps_clear_of_where_it_is_built() {
        for win in [(1280, 720), (1920, 1080), (2560, 1440)] {
            let (w, h) = (win.0 as i32, win.1 as i32);
            for place in [
                (200, 100),
                (w - 200, 100),
                (200, h - 100),
                (w - 200, h - 100),
            ] {
                for cards in 1..=6 {
                    let r = panel(win, Some(place), cards);
                    assert!(!r.contains(place.0, place.1), "{win:?} {place:?}");
                    assert!(r.x >= 0 && r.y >= 0 && r.right() <= w && r.bottom() <= h);
                }
            }
        }
    }
}
