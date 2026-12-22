//! Immediate-mode UI framework for the 2D renderer.
//!
//! This module contains the UI data structures and logic that are independent
//! of any graphics backend. It lives outside the `graphics` feature so it can
//! be tested in the default build.
//!
//! The UI is described as plain data each frame (immediate mode). No widget
//! tree is kept between frames.
//!
//! One file per screen; this one holds the element types and input routing.

mod action_bar;
mod build;
mod death;
mod debug_menu;
mod escape;
mod helm;
mod inventory;
mod menu;
mod pickup;
mod prompt;
mod resource_counter;
mod skills;

pub use action_bar::*;
pub use build::*;
pub use death::*;
pub use debug_menu::*;
pub use escape::*;
pub use helm::*;
pub use inventory::*;
pub use menu::*;
pub use pickup::*;
pub use prompt::*;
pub use resource_counter::*;
pub use skills::*;

use crate::render::input::StarstrataInput;

/// A filled box; one above the window's top edge starts at it.
pub(crate) fn filled(r: Rect, fill: (u8, u8, u8, u8)) -> UiElement {
    UiElement::Panel {
        x: r.x,
        y: r.y.max(0) as u32,
        w: r.w,
        h: r.h,
        fill,
    }
}

/// One line of text with its top-left at `(x, y)`.
pub(crate) fn line(
    (x, y): (i32, i32),
    size: u32,
    color: (u8, u8, u8, u8),
    text: &str,
) -> UiElement {
    UiElement::Text {
        x,
        y: y.max(0) as u32,
        size,
        color,
        text: text.to_string(),
    }
}

/// Anchor point for positioning UI elements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Anchor {
    /// Top-left corner of the element is at (x, y).
    #[default]
    TopLeft,
    /// Center of the element is at (x, y).
    Center,
    /// Bottom-right corner of the element is at (x, y).
    BottomRight,
}

/// A single UI element to be drawn.
///
/// Elements are drawn in the order they appear in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiElement {
    /// A filled rectangle panel with RGBA color.
    Panel {
        x: i32,
        y: u32,
        w: u32,
        h: u32,
        fill: (u8, u8, u8, u8),
    },
    /// A single line of text.
    Text {
        x: i32,
        y: u32,
        size: u32, // Stored as integer pixels * 100 for exact comparison
        color: (u8, u8, u8, u8),
        text: String,
    },
    /// A block of text with a background panel, laid out at draw time.
    ///
    /// The background panel is sized to the content plus 8px padding on all sides.
    TextBlock {
        anchor: Anchor,
        x: i32,
        y: u32,
        lines: Vec<String>,
        size: u32, // Stored as integer pixels * 100 for exact comparison
    },
    /// A selectable menu with a title and rows.
    ///
    /// The menu is laid out at draw time: a background panel sized to the content
    /// plus 8px padding, a title line with a 1px divider, then the rows.
    /// The selected row gets a highlight bar behind it.
    /// Rows whose `dimmed` entry is true are drawn in a dimmed color (e.g. an
    /// unaffordable build row).
    Menu {
        anchor: Anchor,
        x: i32,
        y: u32,
        title: String,
        rows: Vec<String>,
        /// Whether each row is dimmed, parallel to `rows`.
        dimmed: Vec<bool>,
        selected: Option<usize>,
        size: u32, // Stored as integer pixels * 100 for exact comparison
        /// Whether the title bar has a close button (an "x" at its right).
        closable: bool,
    },
    /// World-space dots for the F4 path debug view.
    ///
    /// Drawn as squares at tile centers, transformed by the camera.
    WorldDots {
        tiles: Vec<(u32, u32)>,
        color: (u8, u8, u8, u8),
    },
    /// An outline around one tile of the view grid (the mouse hover),
    /// transformed by the camera.
    TileOutline {
        x: u32,
        y: u32,
        color: (u8, u8, u8, u8),
    },
    /// A sprite's picture (its south image) in a `size` pixels square on
    /// screen, top-left at `(x, y)`: an item's icon. Not drawn where no
    /// sprites are (the terminal).
    Sprite {
        x: i32,
        y: i32,
        size: u32,
        sprite: crate::render::snapshot::SpriteId,
    },
}

/// Where an input should be routed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// Input goes to the game simulation.
    Game,
    /// Input goes to the menu.
    Menu,
}

/// Route an input based on whether a menu is open.
///
/// This is a pure function for testability.
pub fn route_input(menu_open: bool, _input: StarstrataInput) -> Route {
    if menu_open {
        Route::Menu
    } else {
        Route::Game
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_input_menu_open_routes_to_menu() {
        assert_eq!(route_input(true, StarstrataInput::Up), Route::Menu);
        assert_eq!(route_input(true, StarstrataInput::Back), Route::Menu);
        assert_eq!(route_input(true, StarstrataInput::Confirm), Route::Menu);
    }

    #[test]
    fn route_input_menu_closed_routes_to_game() {
        assert_eq!(route_input(false, StarstrataInput::Up), Route::Game);
        assert_eq!(route_input(false, StarstrataInput::Back), Route::Game);
        assert_eq!(route_input(false, StarstrataInput::Confirm), Route::Game);
    }
}
