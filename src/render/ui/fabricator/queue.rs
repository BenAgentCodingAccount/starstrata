//! What is queued: a dark tray along the bottom, in the machine's own
//! letters. A line each, with its place in large figures: what and what of,
//! how far it is or what is in the way of it, how many, and the buttons that
//! move and remove it.

use super::{FabField, FabHit, FabWindow, QUEUE_ROW, TRAY_GAP, TRAY_HEAD};
use crate::game::fabricator::{Status, MOST_RUNS};
use crate::game::view::FabLine;
use crate::render::ui::shape::Shape;
use crate::render::ui::sheet::{first_line, Sheet};
use crate::render::ui::widgets::{bar, machine, Look};
use crate::render::ui::{filled, theme, Align, ItemIcons, Rect, UiElement};

/// The letters of the queue's name and places, and of what is made.
const PLACE: u32 = 2400;
const NAME: u32 = 1700;
const TAG: u32 = 1300;
/// The well with a line's place, at its left.
const PLACE_W: i32 = 46;

pub(super) fn draw(
    sheet: &mut Sheet<FabHit>,
    (r, lines): (Rect, usize),
    of: &FabWindow,
    icons: &ItemIcons,
) {
    let queue = &of.view.queue;
    // Its corner goes with the window's.
    let tray = Shape::plate(
        r,
        [0, 0, theme::WINDOW_CUT as u8, 0],
        theme::WELL,
        theme::WELL,
    );
    sheet.ui.push(UiElement::Shape(tray));
    sheet
        .ui
        .push(filled(Rect { h: 1, ..r }, theme::WINDOW_EDGE));
    head(sheet, r, of);
    let top = r.y + TRAY_HEAD + TRAY_GAP;
    let across = Rect::new(
        r.x + theme::PAD,
        top,
        r.w as i32 - 2 * theme::PAD,
        QUEUE_ROW,
    );
    if queue.is_empty() {
        let words = "Nothing is queued. Choose what to make and add it.";
        sheet.say(across, Align::Left, theme::TEXT_DIM, words);
    }
    let first = first_line(of.first_line, lines, queue.len());
    for (i, line) in queue.iter().enumerate().skip(first).take(lines) {
        let y = top + (i - first) as i32 * QUEUE_ROW;
        let row = Rect::new(across.x, y, across.w as i32 - 10, QUEUE_ROW - 4);
        draw_line(sheet, row, (i, line), of, icons);
    }
    let list = Rect::new(across.x, top, across.w as i32, lines as i32 * QUEUE_ROW - 4);
    sheet.scroll_bar(list, (first, lines, queue.len()));
}

/// The tray's name, how it goes, and what the machine is at.
fn head(sheet: &mut Sheet<FabHit>, r: Rect, of: &FabWindow) {
    let r = Rect::new(r.x + 1, r.y + 1, r.w as i32 - 2, TRAY_HEAD - 1);
    sheet.ui.push(filled(r, theme::SURFACE_OFF));
    let inside = Rect::new(
        r.x + theme::PAD - 1,
        r.y,
        r.w as i32 - 2 * theme::PAD,
        TRAY_HEAD - 1,
    );
    let words = match of.view.queue.len() {
        0 => "Queue".to_string(),
        n => format!("Queue / {n}"),
    };
    let name = Rect { w: 170, ..inside };
    let title = machine(name, Align::Left, theme::TITLE, theme::TEXT, words);
    sheet.ui.push(title);
    let half = inside.w as i32 / 2;
    let rule = Rect::new(name.right(), r.y, half - 170, TRAY_HEAD - 1);
    if of.view.queue.len() > 1 {
        let words = "Made from 1 down. What can't be made yet is passed over.";
        sheet.note(rule, Align::Left, theme::TEXT_DIM, words);
    }
    if of.view.status != Status::Idle {
        let says = Rect::new(inside.x + half + 10, r.y, half - 10, TRAY_HEAD - 1);
        sheet.note(says, Align::Right, theme::TEXT_DIM, of.view.says.as_str());
    }
}

fn draw_line(
    sheet: &mut Sheet<FabHit>,
    row: Rect,
    (i, line): (usize, &FabLine),
    of: &FabWindow,
    icons: &ItemIcons,
) {
    let stuck = line.stuck.is_some();
    let now = line.now.is_some() && !stuck;
    let h = row.h as i32;
    let back = match (now, sheet.hovers(row)) {
        (true, _) => theme::ACCENT_ROW,
        (false, true) => theme::SURFACE,
        (false, false) => theme::WINDOW,
    };
    sheet.ui.push(filled(row, back));
    // Its place: orange while it is being made, amber where it is held up.
    let (well, figure) = match (stuck, now) {
        (true, _) => (theme::CAUTION, theme::WARN),
        (false, true) => (theme::ACCENT_EDGE, theme::WELL),
        (false, false) => (theme::SURFACE, theme::TEXT),
    };
    let place = Rect::new(row.x, row.y, PLACE_W, h);
    let cut = Shape::plate(place, [8, 0, 0, 0], well, well);
    sheet.ui.push(UiElement::Shape(cut));
    let number = (i + 1).to_string();
    sheet
        .ui
        .push(machine(place, Align::Centre, PLACE, figure, number));
    if let Some(sprite) = icons.get(line.item) {
        sheet.ui.push(UiElement::Sprite {
            x: place.right() + 8,
            y: row.y + 3,
            size: 30,
            sprite,
            tint: None,
        });
    }
    let runs = buttons(sheet, row, (i, line), of);
    let state = Rect::new(runs.x - 262, row.y, 250, h);
    match (&line.stuck, line.now) {
        (Some(why), _) => sheet.note(state, Align::Right, theme::WARN, why.as_str()),
        (None, Some(pct)) => {
            let word = Rect { w: 40, ..state };
            let tag = machine(word, Align::Left, TAG, theme::ACCENT_EDGE, "Now");
            let share = Rect::new(state.right() - 46, row.y, 46, h);
            let done = machine(share, Align::Right, TAG, theme::TEXT, format!("{pct}%"));
            sheet.ui.extend([tag, done]);
            let track = Rect::new(word.right() + 4, row.y + h / 2 - 5, 150, 10);
            sheet
                .ui
                .extend(bar(track, (u64::from(pct), 100), theme::GOOD));
        }
        (None, None) => {}
    }
    let left = place.right() + 50;
    let wide = state.x - left - 10;
    let (name, from) = if line.from.is_empty() {
        (Rect::new(left, row.y, wide, h), None)
    } else {
        let under = Rect::new(left, row.y + 20, wide, h - 21);
        (Rect::new(left, row.y + 2, wide, 20), Some(under))
    };
    let color = if stuck { theme::TEXT_DIM } else { theme::TEXT };
    let what = machine(name, Align::Left, NAME, color, line.name.as_str());
    sheet.ui.push(what);
    if let Some(under) = from {
        sheet.note(under, Align::Left, theme::TEXT_DIM, line.from.as_str());
    }
}

/// From the right: remove, down, up, how many. The box of the last.
fn buttons(
    sheet: &mut Sheet<FabHit>,
    row: Rect,
    (i, line): (usize, &FabLine),
    of: &FabWindow,
) -> Rect {
    let side = row.h as i32 - 8;
    let place = |n: i32| Rect::new(row.right() - n * (side + 4), row.y + 4, side, side);
    sheet.button(place(1), "×", Look::Danger, Some(FabHit::Remove(i)));
    let last = i + 1 == of.view.queue.len();
    let down = (!last).then_some(FabHit::Down(i));
    sheet.button(place(2), "▼", Look::Normal, down);
    let up = (i > 0).then_some(FabHit::Up(i));
    sheet.button(place(3), "▲", Look::Normal, up);
    let runs = Rect::new(place(3).x - 150, row.y + 4, 138, side);
    let does = [
        (line.runs > 1).then(|| FabHit::Runs(i, line.runs - 1)),
        (line.runs < MOST_RUNS).then(|| FabHit::Runs(i, line.runs + 1)),
        Some(FabHit::Type(FabField::Runs(i))),
    ];
    sheet.stepper(runs, (line.runs, of.typed(FabField::Runs(i))), does);
    runs
}
