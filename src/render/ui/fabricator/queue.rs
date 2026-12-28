//! What is queued, a line each: what and what of, how far it is or what is
//! in the way of it, how many, and the buttons that move and remove it.

use super::{FabField, FabHit, FabWindow, HEAD_H, QUEUE_LINES, QUEUE_ROW};
use crate::game::fabricator::{Status, MOST_RUNS};
use crate::render::ui::sheet::{first_line, Sheet};
use crate::render::ui::widgets::{bar, heading, table_row, Look, Rich};
use crate::render::ui::{filled, theme, Align, ItemIcons, Rect, UiElement};

pub(super) fn draw(sheet: &mut Sheet<FabHit>, r: Rect, of: &FabWindow, icons: &ItemIcons) {
    let queue = &of.view.queue;
    let head = Rect {
        h: HEAD_H as u32,
        ..r
    };
    let words = match queue.len() {
        0 => "Queue".to_string(),
        n => format!("Queue, {n}"),
    };
    let rule = Rect::new(r.x, r.y, r.w as i32 / 2, HEAD_H);
    sheet.ui.extend(heading(rule, &words));
    let says = Rect::new(rule.right() + 10, r.y, r.w as i32 / 2 - 10, HEAD_H);
    if of.view.status != Status::Idle {
        sheet.note(says, Align::Right, theme::TEXT_DIM, of.view.says.as_str());
    }
    if queue.is_empty() {
        let row = Rect::new(r.x + 10, head.bottom(), r.w as i32 - 20, QUEUE_ROW);
        let words = "Nothing is queued. Choose what to make and add it.";
        sheet.note(row, Align::Left, theme::TEXT_DIM, words);
    }
    let first = first_line(of.first_line, QUEUE_LINES, queue.len());
    for (i, line) in queue.iter().enumerate().skip(first).take(QUEUE_LINES) {
        let y = head.bottom() + (i - first) as i32 * QUEUE_ROW;
        let row = Rect::new(r.x, y, r.w as i32 - 10, QUEUE_ROW);
        let stuck = line.stuck.as_ref();
        let hovered = sheet.hovers(row);
        sheet.ui.extend(table_row(row, i, false, hovered));
        let row = Rect::new(row.x, row.y, row.w as i32, QUEUE_ROW - 3);
        // At its left: amber where something is in the way, green at work.
        let how = match (stuck, line.now) {
            (Some(_), _) => Some(theme::CAUTION_EDGE),
            (None, Some(_)) => Some(theme::GOOD),
            (None, None) => None,
        };
        let edge = Rect::new(row.x, row.y, 3, row.h as i32);
        sheet.ui.extend(how.map(|color| filled(edge, color)));
        if let Some(sprite) = icons.get(line.item) {
            sheet.ui.push(UiElement::Sprite {
                x: row.x + 8,
                y: row.y + 3,
                size: 21,
                sprite,
                tint: None,
            });
        }
        // From the right: remove, down, up, how many.
        let side = row.h as i32 - 4;
        let place = |n: i32| Rect::new(row.right() - 4 - n * (side + 4) + 4, row.y + 2, side, side);
        let remove = Some(FabHit::Remove(i));
        sheet.button(place(1), "×", Look::Danger, remove);
        let down = (i + 1 < queue.len()).then_some(FabHit::Down(i));
        sheet.button(place(2), "▼", Look::Normal, down);
        sheet.button(
            place(3),
            "▲",
            Look::Normal,
            (i > 0).then_some(FabHit::Up(i)),
        );
        let runs = Rect::new(place(3).x - 134, row.y + 2, 122, side);
        let does = [
            (line.runs > 1).then(|| FabHit::Runs(i, line.runs - 1)),
            (line.runs < MOST_RUNS).then(|| FabHit::Runs(i, line.runs + 1)),
            Some(FabHit::Type(FabField::Runs(i))),
        ];
        sheet.stepper(runs, (line.runs, of.typed(FabField::Runs(i))), does);
        let state = Rect::new(runs.x - 250, row.y, 238, row.h as i32);
        match (stuck, line.now) {
            (Some(why), _) => {
                sheet.note(state, Align::Right, theme::WARN, why.as_str());
            }
            (None, Some(pct)) => {
                let track = Rect::new(state.x + 60, row.y + 9, 178, 9);
                let done = (u64::from(pct), 100);
                sheet.ui.extend(bar(track, done, theme::GOOD));
            }
            (None, None) => {}
        }
        let words = Rect::new(row.x + 34, row.y, state.x - row.x - 44, row.h as i32);
        let mut name = Rich::from(line.name.as_str());
        if !line.from.is_empty() {
            name = name.plain(&format!("  ·  {}", line.from));
        }
        let color = if stuck.is_some() {
            theme::TEXT_DIM
        } else {
            theme::TEXT
        };
        sheet.note(words, Align::Left, color, name);
    }
    let list = Rect::new(r.x, head.bottom(), r.w as i32, r.h as i32 - HEAD_H - 3);
    sheet.scroll_bar(list, (first, QUEUE_LINES, queue.len()));
}
