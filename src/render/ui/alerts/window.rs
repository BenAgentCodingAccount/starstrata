//! The alerts window: what goes wrong now, dismissed or not, and what did.

use super::super::console::{frame, open_over};
use super::super::sheet::{first_line, Sheet};
use super::super::theme;
use super::super::widgets::{self, Look};
use super::super::{Align, Rect, UiElement};

const W: i32 = 820;
const LINE_H: i32 = 36;
const MOST: usize = 14;
const HEAD_H: i32 = 46;
const FOOT_H: i32 = 46;
const BUTTON_W: i32 = 100;
const SINCE_W: i32 = 190;
const NAME_W: i32 = 170;

/// Which of the two lists shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AlertsPage {
    #[default]
    Active,
    History,
}

/// One trouble, as listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertRow {
    /// Its number ([`crate::game::alert_log::Case`]).
    pub number: u64,
    pub name: String,
    pub deadly: bool,
    pub what: String,
    /// When it began and how long it went on, in words.
    pub when: String,
    /// Its card is off the screen for now.
    pub dismissed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertsView {
    pub page: AlertsPage,
    /// The newest first.
    pub rows: Vec<AlertRow>,
    /// How many go on, for the button.
    pub active: usize,
    /// The first row shown.
    pub first: usize,
    /// Whether a serious one drops the game to 1x.
    pub slows: bool,
}

/// What a click on the window does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertsWindowHit {
    Panel,
    Close,
    Page(AlertsPage),
    /// See where the trouble with this number is, or was.
    Look(u64),
    /// Dismiss the kind of the trouble with this number, or show it again.
    Dismiss(u64),
    DismissAll,
    Slows,
}

/// How many rows fit a window `h` high.
fn room(h: u32) -> usize {
    let around = theme::TITLE_H + HEAD_H + FOOT_H + theme::PAD;
    let high = h as i32 - 2 * theme::SCREEN_MARGIN - around;
    ((high / LINE_H).max(3) as usize).min(MOST)
}

/// The furthest a list of `len` scrolls in a window `h` high.
pub fn alerts_last(len: usize, h: u32) -> usize {
    len.saturating_sub(room(h))
}

/// The window drawn, what is under `cursor` brighter.
pub fn alerts_sheet(
    view: &AlertsView,
    (win_w, win_h): (u32, u32),
    cursor: Option<(i32, i32)>,
) -> Sheet<AlertsWindowHit> {
    use AlertsWindowHit as Hit;
    let shown = room(win_h);
    let first = first_line(view.first, shown, view.rows.len());
    let wide = W.min(win_w as i32 - 2 * theme::SCREEN_MARGIN);
    let high = theme::TITLE_H + HEAD_H + shown as i32 * LINE_H + FOOT_H + theme::PAD;
    let (x, y) = ((win_w as i32 - wide) / 2, (win_h as i32 - high) / 2);
    let panel = Rect::new(x, y, wide, high);
    let mut sheet = Sheet::new(cursor);
    sheet.ui = frame(panel, "Alerts", "ALR-1", cursor);
    sheet.spot(panel, Hit::Panel);
    sheet.spot(widgets::close_button(panel), Hit::Close);
    let inner = panel.inset(theme::PAD, 0);
    let mut x = inner.x;
    let active = format!("Active  {}", view.active);
    let pages = [
        (AlertsPage::Active, active.as_str()),
        (AlertsPage::History, "History"),
    ];
    for (page, word) in pages {
        let w = widgets::button_width(word);
        let r = Rect::new(x, panel.y + theme::TITLE_H + 2, w, theme::BUTTON_H);
        let look = Look::on(page == view.page);
        sheet.button(r, word, look, Some(Hit::Page(page)));
        x += w + theme::GAP;
    }
    let top = panel.y + theme::TITLE_H + HEAD_H;
    let list = Rect::new(inner.x, top, inner.w as i32, shown as i32 * LINE_H);
    if view.rows.is_empty() {
        let none = match view.page {
            AlertsPage::Active => "Nothing is wrong",
            AlertsPage::History => "Nothing has gone wrong yet",
        };
        sheet.say(list, Align::Centre, theme::TEXT_DIM, none);
    }
    for (i, row) in view.rows.iter().skip(first).take(shown).enumerate() {
        let y = list.y + i as i32 * LINE_H;
        let r = Rect::new(list.x, y, list.w as i32 - 10, LINE_H - 4);
        draw_row(&mut sheet, r, row, view.page == AlertsPage::Active);
    }
    sheet.scroll_bar(list, (first, shown, view.rows.len()));
    let foot = |x: i32, w: i32| Rect::new(x, list.bottom() + 8, w, theme::BUTTON_H);
    let slows = match view.slows {
        true => "Serious ones slow the game to 1x: on",
        false => "Serious ones slow the game to 1x: off",
    };
    let w = widgets::button_width(slows);
    sheet.button(
        foot(inner.x, w),
        slows,
        Look::on(view.slows),
        Some(Hit::Slows),
    );
    if view.page == AlertsPage::Active {
        let w = widgets::button_width("Dismiss all");
        let any = view.rows.iter().any(|r| !r.dismissed);
        let does = any.then_some(Hit::DismissAll);
        sheet.button(
            foot(inner.right() - w, w),
            "Dismiss all",
            Look::Normal,
            does,
        );
    }
    sheet.ui.push(UiElement::Shape(open_over(panel)));
    sheet
}

fn draw_row(sheet: &mut Sheet<AlertsWindowHit>, r: Rect, row: &AlertRow, active: bool) {
    sheet.row(r, false, AlertsWindowHit::Look(row.number));
    let part = |x: i32, w: i32| Rect::new(x, r.y, w, r.h as i32);
    let end = match active {
        true => r.right() - BUTTON_W,
        false => r.right() - 10,
    };
    let ink = match (row.dismissed, row.deadly) {
        (true, _) => theme::TEXT_DIM,
        (false, true) => theme::BAD,
        (false, false) => theme::WARN,
    };
    if !row.dismissed {
        let mark = Rect::new(r.x + 8, r.centre().1 - 8, 16, 16);
        sheet.ui.extend(widgets::sign(mark, row.deadly));
    }
    let name = part(r.x + 32, NAME_W - 22);
    sheet.say(name, Align::Left, ink, row.name.as_str());
    let when = part(end - SINCE_W - 10, SINCE_W);
    let what = part(r.x + 10 + NAME_W, when.x - r.x - NAME_W - 20);
    let words = super::super::activity::shorten(&row.what, theme::BODY, what.w as i32);
    sheet.say(what, Align::Left, theme::TEXT, words);
    sheet.note(when, Align::Right, theme::TEXT_DIM, row.when.as_str());
    if active {
        let word = if row.dismissed { "Show" } else { "Dismiss" };
        let button = Rect::new(end, r.y + 1, BUTTON_W, r.h as i32 - 2);
        let does = AlertsWindowHit::Dismiss(row.number);
        sheet.button(button, word, Look::Normal, Some(does));
    }
}
