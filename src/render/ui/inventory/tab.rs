//! The inventory tab: a small button always at the window's bottom-left.
//! Clicking it opens or collapses the inventory panel (key I does too);
//! the panel opens just above it until it is dragged elsewhere.

use super::layout::{Rect, MARGIN};
use crate::render::ui::UiElement;

/// Width of the tab.
pub const TAB_W: u32 = 150;
/// Height of the tab.
pub const TAB_H: u32 = 26;
/// Space between the tab and the window's bottom edge.
pub const TAB_BOTTOM: i32 = 8;
/// Space between the panel's default spot and the tab.
pub const TAB_GAP: i32 = 6;

/// The tab's box in a `win` sized window.
pub fn tab_rect((_, win_h): (u32, u32)) -> Rect {
    Rect {
        x: MARGIN,
        y: (win_h as i32 - TAB_BOTTOM - TAB_H as i32).max(0),
        w: TAB_W,
        h: TAB_H,
    }
}

/// The tab's look: brighter while the panel is open or the mouse is on it.
pub fn tab_elements(win: (u32, u32), open: bool, hovered: bool) -> Vec<UiElement> {
    let r = tab_rect(win);
    let fill = match (open, hovered) {
        (true, _) => (54, 84, 150, 240),
        (false, true) => (58, 64, 86, 240),
        (false, false) => (24, 28, 40, 225),
    };
    let label = if open {
        "Inventory (I)  -"
    } else {
        "Inventory (I)  +"
    };
    vec![
        UiElement::Panel {
            x: r.x,
            y: r.y.max(0) as u32,
            w: r.w,
            h: r.h,
            fill,
        },
        UiElement::Text {
            x: r.x + 10,
            y: (r.y + 5).max(0) as u32,
            size: 1300,
            color: (230, 235, 255, 255),
            text: label.to_string(),
        },
    ]
}
