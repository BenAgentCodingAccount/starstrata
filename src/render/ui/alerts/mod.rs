//! The alerts on screen (`docs/design/alerts.md`): a short stack of cards at
//! the right edge, one a kind, the most serious first, with a button under
//! them that opens the window (`window.rs`: what goes on, and what did). Laid
//! out and drawn here; what a click does is the window game's
//! (`src/app/graphics/alerts_panel/`).

mod window;

pub use window::{alerts_last, alerts_sheet, AlertRow, AlertsPage, AlertsView, AlertsWindowHit};

use super::sheet::Sheet;
use super::theme;
use super::widgets::{self, Look, Tooltip};
use super::{Align, Rect};
use crate::game::defs::AlertKind;

/// The most cards shown at once.
pub const MOST_CARDS: usize = 5;
const CARD_W: i32 = 236;
const CARD_H: i32 = 46;
const BUTTON_H: i32 = 32;
/// How large the sign on a card is.
const SIGN: i32 = 18;
/// Under the clock and the level.
const TOP: i32 = 104;
/// The most of a kind its tooltip lists.
const LISTED: usize = 8;

/// One kind of trouble that goes on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertCard {
    pub kind: AlertKind,
    pub name: String,
    pub advice: String,
    /// Red, not amber.
    pub deadly: bool,
    /// New, and serious: lit just now.
    pub flash: bool,
    /// Each of them, the newest first: what it is about, and since when.
    pub cases: Vec<(String, String)>,
}

/// The cards, and how much more there is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CardsView {
    /// Those not dismissed.
    pub cards: Vec<AlertCard>,
    /// How many kinds go on that are dismissed.
    pub dismissed: usize,
}

/// What a click on the stack does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardHit {
    Look(AlertKind),
    Dismiss(AlertKind),
    /// Open the window.
    Window,
}

/// The stack drawn, its right edge at `right`; the tooltip of the card under
/// `cursor` too, in window `win`.
pub fn alert_cards(
    view: &CardsView,
    right: i32,
    win: (u32, u32),
    cursor: Option<(i32, i32)>,
) -> Sheet<CardHit> {
    let mut sheet = Sheet::new(cursor);
    let mut tip = None;
    let shown = view.cards.len().min(MOST_CARDS);
    for (i, card) in view.cards.iter().take(shown).enumerate() {
        let y = TOP + i as i32 * (CARD_H + theme::GAP);
        let r = Rect::new(right - CARD_W, y, CARD_W, CARD_H);
        draw_card(&mut sheet, card, r);
        if sheet.hovers(r) {
            tip = Some((tooltip(card), r));
        }
    }
    let y = TOP + shown as i32 * (CARD_H + theme::GAP);
    let more = view.cards.len() - shown + view.dismissed;
    let words = match more {
        0 => "Alerts".to_string(),
        n => format!("Alerts  +{n}"),
    };
    let w = widgets::button_width(&words);
    let button = Rect::new(right - w, y, w, BUTTON_H);
    sheet.button(button, &words, Look::Normal, Some(CardHit::Window));
    if let Some((tip, r)) = tip {
        // Beside the card, on the side with room.
        let wide = tip.width();
        let left = r.x - wide - theme::GAP;
        let x = if left > 0 {
            left
        } else {
            r.right() + theme::GAP
        };
        sheet.ui.extend(tip.elements((x, r.y), win));
    }
    sheet
}

fn draw_card(sheet: &mut Sheet<CardHit>, card: &AlertCard, r: Rect) {
    let look = if card.deadly {
        Look::Danger
    } else {
        Look::Caution
    };
    let (fill, edge, ink) = look.colors(sheet.hovers(r) || card.flash);
    let edge = if card.flash { theme::TEXT } else { edge };
    sheet.ui.push(widgets::plate(r, fill, edge));
    let mark = Rect::new(r.x + 9, r.y + 6, SIGN, SIGN);
    sheet.ui.extend(widgets::sign(mark, card.deadly));
    sheet.spot(r, CardHit::Look(card.kind));
    let side = 24;
    let close = Rect::new(r.right() - side - 4, r.y + 4, side, side);
    let left = mark.right() + 8;
    let words = close.x - 4 - left;
    let name = match card.cases.len() {
        0 | 1 => card.name.clone(),
        n => format!("{}  ×{n}", card.name),
    };
    sheet.say(Rect::new(left, r.y + 3, words, 22), Align::Left, ink, name);
    if let Some((what, _)) = card.cases.first() {
        let line = Rect::new(left, r.y + 24, words, 18);
        let what = super::activity::shorten(what, theme::SMALL, words);
        sheet.note(line, Align::Left, theme::TEXT, what);
    }
    sheet.button(close, "×", Look::Normal, Some(CardHit::Dismiss(card.kind)));
}

fn tooltip(card: &AlertCard) -> Tooltip {
    let listed = card.cases.iter().take(LISTED);
    let mut rows: Vec<_> = listed
        .map(|(what, since)| (what.as_str().into(), since.as_str().into()))
        .collect();
    if card.cases.len() > LISTED {
        let more = format!("and {} more", card.cases.len() - LISTED);
        rows.push((more.as_str().into(), "".into()));
    }
    Tooltip {
        title: card.name.as_str().into(),
        rows,
        note: card.advice.clone(),
    }
}

#[cfg(test)]
mod tests;
