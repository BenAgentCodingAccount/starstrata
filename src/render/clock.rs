//! The ship's clock, at the top of the window beside the speed buttons. A
//! click on it opens everyone's schedules.

use crate::game::clock::ShipTime;
use crate::render::speed_buttons;
use crate::render::ui::widgets::{button, Look};
use crate::render::ui::{theme, Rect, UiElement};

const WIDTH: i32 = 136;

/// The time in words: "Day 2  07:30".
pub fn clock_text(time: ShipTime) -> String {
    format!("Day {}  {:02}:{:02}", time.day, time.hour, time.minute)
}

/// Where it is in a window `win_w` wide.
pub fn clock_rect(win_w: u32) -> Rect {
    let speeds = speed_buttons::left_edge(win_w);
    let y = theme::SCREEN_MARGIN;
    Rect::new(speeds - 8 - WIDTH, y, WIDTH, theme::BUTTON_H)
}

/// The clock at `time`, brighter under `cursor`.
pub fn clock(time: ShipTime, win_w: u32, cursor: Option<(i32, i32)>) -> Vec<UiElement> {
    let r = clock_rect(win_w);
    let on = cursor.is_some_and(|(x, y)| r.contains(x, y));
    button(r, &clock_text(time), Look::Normal, on)
}
