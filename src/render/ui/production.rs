//! The production window: every machine of the player's that makes things,
//! under a heading for each kind, with what it does or waits for. A click on
//! one opens its own window.

use super::console::{frame, open_over};
use super::sheet::{first_line, Sheet};
use super::theme::{self, Rgba};
use super::widgets::{self, bar, heading, key_button, Look};
use super::{skills_tab_rect, Align, Rect, UiElement};
use crate::game::view::{ProductionMachine, Running, PRODUCTION};
use crate::game::world::Position;

const W: i32 = 900;
const LINE_H: i32 = 36;
/// The most lines shown at once, headings too.
const MOST: usize = 15;
const SUM_H: i32 = 34;
const BAR_W: i32 = 120;
const QUEUE_W: i32 = 90;
const PLACE_W: i32 = 230;
const DOT: i32 = 10;
const TAB_W: i32 = 150;

/// What the tab and the free camera bar's button are called, and their key.
pub const PRODUCTION_TAB: (&str, &str) = ("Machines", ",");

/// What a click on the window does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProductionHit {
    /// The window, on nothing that does anything.
    Panel,
    Close,
    Machine(Position),
}

/// A line of the list.
enum Line<'a> {
    Heading(&'a str),
    Machine(&'a ProductionMachine),
}

fn lines(all: &[ProductionMachine]) -> Vec<Line<'_>> {
    let mut out = Vec::new();
    for kind in PRODUCTION {
        let mut of = all.iter().filter(|m| m.kind == kind).peekable();
        out.extend(of.peek().map(|m| Line::Heading(&m.name)));
        out.extend(of.map(Line::Machine));
    }
    out
}

/// How many lines fit a window `h` high.
fn room(h: u32) -> usize {
    let high = h as i32 - 2 * theme::SCREEN_MARGIN - theme::TITLE_H - SUM_H - theme::PAD;
    ((high / LINE_H).max(3) as usize).min(MOST)
}

/// The furthest the list of `all` scrolls in a window `h` high.
pub fn production_last(all: &[ProductionMachine], h: u32) -> usize {
    lines(all).len().saturating_sub(room(h))
}

fn color(running: Running) -> Rgba {
    match running {
        Running::Works(_) => theme::GOOD,
        Running::Waits => theme::WARN,
        Running::Stopped => theme::BAD,
        Running::Idle => theme::TEXT_OFF,
    }
}

/// How many there are, and how many of them do what.
fn sum(all: &[ProductionMachine]) -> String {
    let count = |of: fn(&Running) -> bool| all.iter().filter(|m| of(&m.running)).count();
    let parts = [
        (count(|r| matches!(r, Running::Works(_))), "working"),
        (count(|r| *r == Running::Waits), "waiting"),
        (count(|r| *r == Running::Stopped), "stopped"),
        (count(|r| *r == Running::Idle), "idle"),
    ];
    let said = parts.iter().filter(|p| p.0 > 0);
    let said: Vec<String> = said.map(|(n, word)| format!("{n} {word}")).collect();
    said.join("  ·  ")
}

/// The window, listing `all` from line `first`; what is under `cursor`
/// brighter.
pub fn production_sheet(
    all: &[ProductionMachine],
    first: usize,
    (win_w, win_h): (u32, u32),
    cursor: Option<(i32, i32)>,
) -> Sheet<ProductionHit> {
    let lines = lines(all);
    let shown = lines.len().clamp(3, room(win_h));
    let first = first_line(first, shown, lines.len());
    let wide = W.min(win_w as i32 - 2 * theme::SCREEN_MARGIN);
    let high = theme::TITLE_H + SUM_H + shown as i32 * LINE_H + theme::PAD;
    let (x, y) = ((win_w as i32 - wide) / 2, (win_h as i32 - high) / 2);
    let panel = Rect::new(x, y, wide, high);
    let mut sheet = Sheet::new(cursor);
    sheet.ui = frame(panel, "Machines", "PRD-1", cursor);
    sheet.spot(panel, ProductionHit::Panel);
    sheet.spot(widgets::close_button(panel), ProductionHit::Close);
    let inner = panel.inset(theme::PAD, 0);
    let top = Rect::new(inner.x, panel.y + theme::TITLE_H, inner.w as i32, SUM_H);
    let list = Rect::new(inner.x, top.bottom(), inner.w as i32, shown as i32 * LINE_H);
    if all.is_empty() {
        let none = "Nothing built yet that makes things";
        sheet.say(list, Align::Centre, theme::TEXT_DIM, none);
    }
    sheet.say(top, Align::Left, theme::TEXT_DIM, sum(all));
    for (i, line) in lines.iter().skip(first).take(shown).enumerate() {
        let y = list.y + i as i32 * LINE_H;
        let r = Rect::new(list.x, y, list.w as i32 - 10, LINE_H - 4);
        match line {
            Line::Heading(name) => sheet.ui.extend(heading(r, name)),
            Line::Machine(machine) => row(&mut sheet, r, machine),
        }
    }
    sheet.scroll_bar(list, (first, shown, lines.len()));
    sheet.ui.push(UiElement::Shape(open_over(panel)));
    sheet
}

/// One machine's row in `r`.
fn row(sheet: &mut Sheet<ProductionHit>, r: Rect, machine: &ProductionMachine) {
    sheet.row(r, false, ProductionHit::Machine(machine.at));
    let color = color(machine.running);
    let dot = Rect::new(r.x + 10, r.centre().1 - DOT / 2, DOT, DOT);
    sheet.ui.push(UiElement::Frame {
        rect: dot,
        fill: color,
        edge: color,
        cut: DOT as u32 / 2,
        raised: false,
    });
    let place = Rect::new(dot.right() + 10, r.y, PLACE_W, r.h as i32);
    let queue = Rect::new(r.right() - 10 - QUEUE_W, r.y, QUEUE_W, r.h as i32);
    let meter = Rect::new(queue.x - 10 - BAR_W, r.centre().1 - 5, BAR_W, 10);
    let says = Rect::new(
        place.right() + 10,
        r.y,
        meter.x - place.right() - 20,
        r.h as i32,
    );
    sheet.say(place, Align::Left, theme::TEXT, machine.place.as_str());
    let words = match machine.running {
        Running::Idle => theme::TEXT_DIM,
        Running::Works(_) => theme::TEXT,
        _ => color,
    };
    sheet.say(says, Align::Left, words, machine.says.as_str());
    if let Running::Works(Some(pct)) = machine.running {
        sheet.ui.extend(bar(meter, (pct.into(), 100), color));
    }
    if machine.queued > 0 {
        let queued = format!("{} queued", machine.queued);
        sheet.note(queue, Align::Right, theme::TEXT_DIM, queued);
    }
}

/// The tab: beside the skills tab, at the window's bottom-left.
pub fn production_tab_rect(win: (u32, u32)) -> Rect {
    let skills = skills_tab_rect(win);
    Rect::new(
        skills.right() + theme::GAP,
        skills.y,
        TAB_W,
        skills.h as i32,
    )
}

/// The tab's look, brighter under the mouse.
pub fn production_tab_elements(win: (u32, u32), hovered: bool) -> Vec<UiElement> {
    let (name, key) = PRODUCTION_TAB;
    key_button(production_tab_rect(win), name, key, Look::Normal, hovered)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::TileKind;

    fn machine(kind: TileKind, x: u16, running: Running) -> ProductionMachine {
        ProductionMachine {
            at: Position::primary(x, 0),
            kind,
            name: format!("{kind:?}"),
            place: "Station".to_string(),
            running,
            says: "Nothing to make".to_string(),
            queued: 0,
        }
    }

    #[test]
    fn a_click_on_a_row_is_its_machine_and_on_a_heading_nothing() {
        let all = [
            machine(TileKind::Stove, 1, Running::Idle),
            machine(TileKind::Stove, 2, Running::Works(Some(40))),
        ];
        let sheet = production_sheet(&all, 0, (1280, 720), None);
        let of = |x| ProductionHit::Machine(Position::primary(x, 0));
        for x in [1, 2] {
            let spot = sheet.spots.iter().find(|s| s.1 == of(x)).unwrap();
            assert_eq!(sheet.at(spot.0.centre()), Some(of(x)));
        }
        let head = sheet.ui.iter().find(|e| e.text() == Some("STOVE")).unwrap();
        let UiElement::Label { rect, .. } = head else {
            panic!("a heading is words");
        };
        assert_eq!(sheet.at(rect.centre()), Some(ProductionHit::Panel));
        assert_eq!(sheet.at((0, 0)), None);
        assert!(sheet
            .ui
            .iter()
            .any(|e| e.text() == Some("1 working  ·  1 idle")));
    }

    #[test]
    fn a_long_list_scrolls_to_its_end() {
        let all: Vec<_> = (0..40)
            .map(|x| machine(TileKind::Hydroponics, x, Running::Idle))
            .collect();
        let last = production_last(&all, 720);
        assert!(last > 0);
        let sheet = production_sheet(&all, last, (1280, 720), None);
        let end = ProductionHit::Machine(Position::primary(39, 0));
        assert!(sheet.spots.iter().any(|s| s.1 == end));
        assert_eq!(production_last(&all[..2], 720), 0);
    }
}
