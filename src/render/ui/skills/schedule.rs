//! The panel's Schedule page: everyone's hours, a row each, whoever is
//! selected. A row has a button for each shift and a cell for each hour;
//! what the cells are painted with is picked over them.

use super::super::widgets::{button, label, Look};
use super::super::{filled, theme, Align, Rect, UiElement};
use crate::game::clock::{Slot, HOURS};
use crate::game::view::ScheduleRow;

/// From the page's top to the first row.
const HEAD: i32 = theme::BUTTON_H + 12;
/// How far apart the rows are, and at least with many of them.
const LINE: i32 = 34;
const LEAST_LINE: i32 = 26;
const SHIFT_W: i32 = 72;
const CELL_W: i32 = 13;
const CELL_H: i32 = 22;
/// Between the names, the shifts and the hours.
const GAP: i32 = 10;

/// What the page shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleView {
    pub rows: Vec<ScheduleRow>,
    /// The shifts there are, by name.
    pub shifts: Vec<String>,
    /// What a click on an hour makes it.
    pub brush: Slot,
    /// The hour it is.
    pub hour: u8,
}

/// Something on the page to click.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScheduleSpot {
    Brush(Slot),
    /// The person, and which shift.
    Shift(u64, usize),
    /// The person, and which hour.
    Hour(u64, u8),
}

/// The colour an hour of `slot` has.
pub fn slot_color(slot: Slot) -> theme::Rgba {
    match slot {
        Slot::Sleep => theme::EDGE,
        Slot::Work => theme::ACCENT_EDGE,
        Slot::Free => theme::GOOD,
    }
}

/// How far apart `rows` rows are on `page`.
fn line(page: Rect, rows: usize) -> i32 {
    ((page.h as i32 - HEAD) / rows.max(1) as i32).clamp(LEAST_LINE, LINE)
}

/// Where the hours begin on `page`.
fn hours_from(page: Rect) -> i32 {
    page.right() - HOURS as i32 * CELL_W
}

fn row_top(page: Rect, rows: usize, i: usize) -> i32 {
    page.y + HEAD + i as i32 * line(page, rows)
}

/// Everything to click on `page`, and where.
pub(super) fn spots(view: &ScheduleView, page: Rect) -> Vec<(ScheduleSpot, Rect)> {
    let brush = |(i, slot): (usize, Slot)| {
        let x = page.x + i as i32 * (SHIFT_W + 4);
        let r = Rect::new(x, page.y, SHIFT_W, theme::BUTTON_H);
        (ScheduleSpot::Brush(slot), r)
    };
    let mut out: Vec<_> = Slot::ALL.into_iter().enumerate().map(brush).collect();
    let hours = hours_from(page);
    let tall = line(page, view.rows.len());
    let shifts = hours - GAP - view.shifts.len() as i32 * (SHIFT_W + 4);
    for (i, row) in view.rows.iter().enumerate() {
        let y = row_top(page, view.rows.len(), i);
        for s in 0..view.shifts.len() {
            let x = shifts + s as i32 * (SHIFT_W + 4);
            let r = Rect::new(x, y, SHIFT_W, tall - 6);
            out.push((ScheduleSpot::Shift(row.id, s), r));
        }
        for h in 0..HOURS {
            let r = Rect::new(
                hours + h as i32 * CELL_W,
                y + (tall - 6 - CELL_H) / 2,
                CELL_W,
                CELL_H,
            );
            out.push((ScheduleSpot::Hour(row.id, h as u8), r));
        }
    }
    out
}

/// The page drawn in `page`.
pub(super) fn schedule_page(
    view: &ScheduleView,
    page: Rect,
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let (small, dim) = (theme::SMALL, theme::TEXT_DIM);
    let hours = hours_from(page);
    let mut out = Vec::new();
    // Every sixth hour named over the cells, and a mark at this one.
    for h in (0..HOURS as i32).step_by(6) {
        let r = Rect::new(hours + h * CELL_W, page.y + 10, 3 * CELL_W, 18);
        out.push(label(r, Align::Left, small, dim, format!("{h:02}")));
    }
    let tall = view.rows.len() as i32 * line(page, view.rows.len()) - 4;
    let now = hours + i32::from(view.hour) * CELL_W;
    let mark = Rect::new(now - 1, page.y + HEAD - 2, CELL_W + 1, tall);
    out.push(filled(mark, theme::TEXT));
    for (i, row) in view.rows.iter().enumerate() {
        let wide = hours - GAP - view.shifts.len() as i32 * (SHIFT_W + 4) - page.x;
        let name = Rect::new(
            page.x,
            row_top(page, view.rows.len(), i),
            wide - 6,
            line(page, view.rows.len()) - 6,
        );
        let color = theme::TEXT;
        out.push(label(
            name,
            Align::Left,
            theme::BODY,
            color,
            row.name.clone(),
        ));
    }
    let row_of = |id: u64| view.rows.iter().find(|r| r.id == id);
    for (spot, r) in spots(view, page) {
        let on = cursor.is_some_and(|(x, y)| r.contains(x, y));
        match spot {
            ScheduleSpot::Brush(slot) => {
                let look = Look::on(slot == view.brush);
                out.extend(button(r, &format!("{slot:?}"), look, on));
                let line = Rect::new(r.x + 8, r.bottom() - 6, r.w as i32 - 16, 3);
                out.push(filled(line, slot_color(slot)));
            }
            ScheduleSpot::Shift(id, s) => {
                let look = Look::on(row_of(id).is_some_and(|row| row.shift == Some(s)));
                out.extend(button(r, &view.shifts[s], look, on));
            }
            ScheduleSpot::Hour(id, h) => {
                let Some(row) = row_of(id) else { continue };
                let slot = row.hours[usize::from(h)];
                let slot = if on { view.brush } else { slot };
                let cell = Rect::new(r.x + 1, r.y, CELL_W - 2, CELL_H);
                out.push(filled(cell, slot_color(slot)));
            }
        }
    }
    out
}
