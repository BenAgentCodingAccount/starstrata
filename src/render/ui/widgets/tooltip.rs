//! The tooltip.

use super::{label, text_width, window, Rich};
use crate::render::ui::{filled, theme, Align, Rect, UiElement};

/// A tooltip: a title, then rows of a name and an amount, with a note
/// under them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tooltip {
    pub title: Rich,
    pub rows: Vec<(Rich, Rich)>,
    pub note: String,
}

impl Tooltip {
    const ROW_H: i32 = 24;
    /// The most rows in one column; more make another.
    const COLUMN: usize = 20;
    /// Space between two columns.
    const BETWEEN: i32 = 28;

    /// Its size, and how wide each column is.
    fn size(&self) -> (i32, i32, i32) {
        let row = |(name, amount): &(Rich, Rich)| {
            text_width(name, theme::BODY) + 28 + text_width(amount, theme::BODY)
        };
        let columns = self.rows.len().div_ceil(Self::COLUMN).max(1) as i32;
        let title = text_width(&self.title, theme::BODY);
        let note = text_width(&self.note, theme::SMALL);
        let words = title.max(note).max(180);
        let rows = self.rows.iter().map(row).max().unwrap_or(0);
        let gaps = (columns - 1) * Self::BETWEEN;
        let each = rows.max((words - gaps + columns - 1) / columns);
        let w = each * columns + gaps + 2 * theme::PAD;
        let lines = self.lines() as i32;
        let rule = if lines == 0 { 0 } else { 8 };
        let note = if self.note.is_empty() {
            0
        } else {
            Self::ROW_H + 4
        };
        (w, Self::ROW_H * (lines + 1) + rule + note + 2 * 10, each)
    }

    /// How wide it is drawn.
    pub fn width(&self) -> i32 {
        self.size().0
    }

    /// How many rows deep it is: its columns as even as they can be.
    fn lines(&self) -> usize {
        let columns = self.rows.len().div_ceil(Self::COLUMN).max(1);
        self.rows.len().div_ceil(columns)
    }

    /// Drawn under the pointer at `(x, y)`, or over it where there is no
    /// room below, so that it never hides what is pointed at.
    pub fn at_pointer(&self, (x, y): (i32, i32), win: (u32, u32)) -> Vec<UiElement> {
        let h = self.size().1;
        let below = y + 26;
        let room = win.1 as i32 - theme::SCREEN_MARGIN;
        let y = if below + h <= room { below } else { y - h - 14 };
        self.elements((x + 14, y), win)
    }

    /// Drawn with its top-left at `(x, y)`, moved to be all in window `win`.
    pub fn elements(&self, (x, y): (i32, i32), (win_w, win_h): (u32, u32)) -> Vec<UiElement> {
        let (w, h, each) = self.size();
        let keep =
            |at: i32, size: i32, all: u32| at.min(all as i32 - theme::SCREEN_MARGIN - size).max(0);
        let r = Rect::new(keep(x, w, win_w), keep(y, h, win_h), w, h);
        let line = |y: i32| Rect::new(r.x + theme::PAD, y, w - 2 * theme::PAD, Self::ROW_H);
        let mut at = r.y + 10;
        let mut out = vec![window(r)];
        let (body, heading) = (theme::BODY, theme::TEXT_HEADING);
        out.push(label(line(at), Align::Left, body, heading, &self.title));
        at += Self::ROW_H;
        let lines = self.lines();
        if lines > 0 {
            let rule = Rect {
                h: 1,
                ..line(at + 3)
            };
            out.push(filled(rule, theme::EDGE));
            at += 8;
        }
        for (i, (name, amount)) in self.rows.iter().enumerate() {
            let (column, down) = ((i / lines) as i32, (i % lines) as i32);
            let x = r.x + theme::PAD + column * (each + Self::BETWEEN);
            let row = Rect::new(x, at + down * Self::ROW_H, each, Self::ROW_H);
            out.push(label(row, Align::Left, body, theme::TEXT, name));
            out.push(label(row, Align::Right, body, theme::TEXT_DIM, amount));
        }
        at += lines as i32 * Self::ROW_H;
        if !self.note.is_empty() {
            let color = theme::TEXT_DIM;
            out.push(label(
                line(at + 4),
                Align::Left,
                theme::SMALL,
                color,
                &self.note,
            ));
        }
        out
    }
}
