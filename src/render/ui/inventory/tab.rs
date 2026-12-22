//! The inventory tab: a small button always at the window's bottom-left.
//! Clicking it opens or collapses the inventory panel (key I does too);
//! the panel opens just above it until it is dragged elsewhere.

use super::layout::MARGIN;
use crate::render::ui::widgets::{key_button, Look};
use crate::render::ui::{theme, Rect, UiElement};

/// Width of the tab.
pub const TAB_W: u32 = 150;
/// Space between it and the tab beside it.
pub const TAB_GAP_X: i32 = theme::GAP;
/// Height of the tab.
pub const TAB_H: u32 = 38;
/// Space between the tab and the window's bottom edge.
pub const TAB_BOTTOM: i32 = theme::SCREEN_MARGIN;
/// Space between the panel's default spot and the tab.
pub const TAB_GAP: i32 = 10;

/// The tab's box in a `win` sized window.
pub fn tab_rect((_, win_h): (u32, u32)) -> Rect {
    Rect {
        x: MARGIN,
        y: (win_h as i32 - TAB_BOTTOM - TAB_H as i32).max(0),
        w: TAB_W,
        h: TAB_H,
    }
}

/// The tab's look: lit while the panel is open, brighter under the mouse.
pub fn tab_elements(win: (u32, u32), open: bool, hovered: bool) -> Vec<UiElement> {
    key_button(tab_rect(win), "Inventory", "I", Look::on(open), hovered)
}
