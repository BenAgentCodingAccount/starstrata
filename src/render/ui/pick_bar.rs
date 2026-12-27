//! The small bar for the things picked with Shift: how many, and a button
//! for each order for all of them. It stands over the bar at the bottom.

use super::item_window::{ItemButton, ItemHit};
use super::widgets::{boxed, button, button_width, label, text_width, Look};
use super::{theme, Align, Rect, UiElement};

/// The bar's box and its buttons', over pixel row `bottom`.
fn layout(title: &str, buttons: &[ItemButton], win_w: u32, bottom: u32) -> (Rect, Vec<Rect>) {
    let words = text_width(title, theme::BODY) + theme::PAD;
    let gap = theme::GAP;
    let all: i32 = buttons.iter().map(|(t, _)| button_width(t) + gap).sum();
    let wide = theme::PAD + words + all + theme::PAD - gap;
    let high = theme::BUTTON_H + theme::PAD;
    let x = (win_w as i32 - wide) / 2;
    let y = bottom as i32 - high - theme::PAD;
    let mut left = x + theme::PAD + words;
    let buttons = buttons.iter().map(|(text, _)| {
        let r = Rect::new(
            left,
            y + theme::PAD / 2,
            button_width(text),
            theme::BUTTON_H,
        );
        left = r.right() + gap;
        r
    });
    let buttons = buttons.collect();
    (Rect::new(x, y, wide, high), buttons)
}

/// The bar; what is under `cursor` brighter.
pub fn pick_bar_elements(
    title: &str,
    buttons: &[ItemButton],
    win_w: u32,
    bottom: u32,
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let (panel, rects) = layout(title, buttons, win_w, bottom);
    let mut out = vec![boxed(panel, theme::WINDOW, theme::WINDOW_EDGE)];
    let words = Rect::new(
        panel.x + theme::PAD,
        panel.y,
        panel.w as i32,
        panel.h as i32,
    );
    out.push(label(words, Align::Left, theme::BODY, theme::TEXT, title));
    for (&(text, does), r) in buttons.iter().zip(rects) {
        let hovered = cursor.is_some_and(|(x, y)| r.contains(x, y));
        let look = if does { Look::Normal } else { Look::Off };
        out.extend(button(r, text, look, hovered));
    }
    out
}

/// What of the bar is at pixel `(x, y)`.
pub fn pick_bar_hit(
    title: &str,
    buttons: &[ItemButton],
    win_w: u32,
    bottom: u32,
    (x, y): (i32, i32),
) -> ItemHit {
    let (panel, rects) = layout(title, buttons, win_w, bottom);
    if !panel.contains(x, y) {
        return ItemHit::Outside;
    }
    let at = rects.iter().position(|r| r.contains(x, y));
    at.map_or(ItemHit::Panel, ItemHit::Button)
}
