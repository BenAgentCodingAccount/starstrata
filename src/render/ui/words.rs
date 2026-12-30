//! The window words to paint on the floor are typed into.

use super::widgets::{self, Look};
use super::{theme, Align, Dept, Rect, UiElement};
use crate::game::world::MOST_LETTERS;

/// What of it is at a pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WordsHit {
    Outside,
    Close,
    Panel,
    Done,
}

const SIZE: (i32, i32) = (460, 190);

/// The window, the line typed and the button.
fn parts((w, h): (u32, u32)) -> (Rect, Rect, Rect) {
    let at = ((w as i32 - SIZE.0) / 2, (h as i32 - SIZE.1) / 2);
    let window = Rect::new(at.0, at.1, SIZE.0, SIZE.1);
    let inner = window.inset(theme::PAD, theme::PAD);
    let top = window.y + theme::TITLE_H + theme::PAD;
    let line = Rect::new(inner.x, top, inner.w as i32, 40);
    let wide = widgets::key_button_width("Paint", "Enter");
    let y = inner.bottom() - theme::BUTTON_H;
    let done = Rect::new(inner.right() - wide, y, wide, theme::BUTTON_H);
    (window, line, done)
}

/// What of the window is at pixel `(x, y)`.
pub fn words_hit(win: (u32, u32), (x, y): (i32, i32)) -> WordsHit {
    let (window, _, done) = parts(win);
    if !window.contains(x, y) {
        WordsHit::Outside
    } else if widgets::close_button(window).contains(x, y) {
        WordsHit::Close
    } else if done.contains(x, y) {
        WordsHit::Done
    } else {
        WordsHit::Panel
    }
}

/// The window drawn with `words` typed.
pub fn words_elements(words: &str, win: (u32, u32), cursor: Option<(i32, i32)>) -> Vec<UiElement> {
    let (window, line, done) = parts(win);
    let mut out = widgets::titled_window(window, Dept::Engineering, "Words to paint", cursor);
    out.push(widgets::boxed(line, theme::WELL, theme::ACCENT_EDGE));
    let typed = format!("{words}|");
    out.push(widgets::label(
        line.inset(12, 0),
        Align::Left,
        theme::TITLE,
        theme::TEXT,
        typed,
    ));
    let left = MOST_LETTERS - words.chars().count().min(MOST_LETTERS);
    let note = Rect::new(line.x, done.y, done.x - line.x - 10, done.h as i32);
    out.push(widgets::label(
        note,
        Align::Left,
        theme::SMALL,
        theme::TEXT_DIM,
        format!("Room for {left} more"),
    ));
    let look = if words.trim().is_empty() {
        Look::Off
    } else {
        Look::Normal
    };
    let over = cursor.is_some_and(|(x, y)| done.contains(x, y));
    out.extend(widgets::key_button(done, "Paint", "Enter", look, over));
    out
}
