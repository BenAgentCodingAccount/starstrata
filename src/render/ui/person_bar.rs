//! The buttons beside the inventory's along the bottom of the window with
//! someone possessed: what concerns that person ([`PersonButton`]). What
//! concerns the station (Machines, Resources, Schedule) has its key only.

use super::inventory::tab_rect;
use super::widgets::{button, button_width, key_button, key_button_width, Look};
use super::{theme, Rect, UiElement};

/// One of the buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonButton {
    Health,
    Skills,
    Mood,
    /// What can be built on the tile they face.
    Build,
    Map,
}

impl PersonButton {
    pub const ALL: [PersonButton; 5] = [
        Self::Health,
        Self::Skills,
        Self::Mood,
        Self::Build,
        Self::Map,
    ];

    /// Its key, if it has one.
    fn key(self) -> Option<&'static str> {
        match self {
            Self::Health | Self::Mood => None,
            Self::Skills => Some("K"),
            Self::Build => Some("B"),
            Self::Map => Some("M"),
        }
    }
}

/// Where each button is, in a window `win`.
pub fn person_buttons(win: (u32, u32)) -> [(PersonButton, Rect); 5] {
    let first = tab_rect(win);
    let mut x = first.right() + theme::GAP;
    PersonButton::ALL.map(|b| {
        let name = format!("{b:?}");
        let w = b
            .key()
            .map_or_else(|| button_width(&name), |key| key_button_width(&name, key));
        let at = Rect::new(x, first.y, w, first.h as i32);
        x = at.right() + theme::GAP;
        (b, at)
    })
}

/// The button at framebuffer pixel `at`.
pub fn person_button_at(win: (u32, u32), (x, y): (i32, i32)) -> Option<PersonButton> {
    let mut all = person_buttons(win).into_iter();
    all.find(|(_, r)| r.contains(x, y)).map(|(b, _)| b)
}

/// The buttons drawn, `open` lit and the one under `cursor` brighter.
pub fn person_bar_elements(
    win: (u32, u32),
    open: Option<PersonButton>,
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let all = person_buttons(win).into_iter();
    all.flat_map(|(b, r)| {
        let hovered = cursor.is_some_and(|(x, y)| r.contains(x, y));
        let (name, look) = (format!("{b:?}"), Look::on(open == Some(b)));
        match b.key() {
            Some(key) => key_button(r, &name, key, look, hovered),
            None => button(r, &name, look, hovered),
        }
    })
    .collect()
}
