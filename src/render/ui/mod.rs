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
//! Every screen is drawn with the shared parts (`widgets.rs`) in the shared
//! colours and sizes (`theme.rs`).

mod action_bar;
pub mod activity;
mod alerts;
mod build;
mod build_palette;
mod choice_table;
pub mod console;
mod craft_tip;
mod death;
mod debug_menu;
mod dept;
mod escape;
mod fabricator;
mod face;
mod helm;
pub mod holo;
mod icons;
mod inventory;
mod item_window;
mod lexicon;
mod materials;
mod menu;
mod person_bar;
mod pick_bar;
mod pickup;
mod production;
mod prompt;
mod rect;
mod resource_counter;
pub mod shape;
mod shape_row;
pub mod sheet;
mod ship;
mod skills;
pub mod suit;
mod system_map;
pub mod theme;
mod tile_window;
mod trade;
mod under_floor;
pub mod wall_screen;
pub mod widgets;
pub mod words;

pub use action_bar::*;
pub use activity::{
    activity_elements, activity_hit, activity_rect, first_end, ActivityView, LogHit, LogLine, Room,
};
pub use alerts::*;
pub use build::*;
pub use build_palette::*;
pub use choice_table::{sorted, SortBy, TableHit, TableState};
pub use craft_tip::craft_tip;
pub use death::*;
pub use debug_menu::*;
pub use dept::Dept;
pub use escape::*;
pub use fabricator::{
    fabricator_area, fabricator_sheet, line_of, listed, queue_lines, FabArea, FabField, FabHit,
    FabWindow, RankedKind,
};
pub use face::{mono_text_width, Face};
pub use helm::*;
pub use icons::ItemIcons;
pub use inventory::*;
pub use item_window::{item_elements, item_hit, Beside, ItemButton, ItemHit, ItemSheet};
pub use lexicon::Lexicon;
pub use materials::{material_sheet, MaterialHit, MaterialSlot, MaterialWindow};
pub use menu::*;
pub use person_bar::*;
pub use pick_bar::{pick_bar_elements, pick_bar_hit};
pub use pickup::*;
pub use production::*;
pub use prompt::*;
pub use rect::Rect;
pub use resource_counter::*;
pub use shape_row::*;
pub use ship::{ship_elements, ship_hit, ShipHit};
pub use skills::*;
pub use system_map::{
    aim_at, first_aim, first_choice, map_plot, next_choice, system_map_elements, system_map_hit,
    target as map_target, wider, MapCamera, MapHit, MapIcons, MapPick,
};
pub use tile_window::{tile_elements, tile_hit, tile_pages, TileHit, TileSheet};
pub use trade::{trade_elements, trade_hit, trade_pages, trade_tabs, TradeHit};
pub use under_floor::{under_floor_elements, under_floor_hit, UnderHit};
use widgets::Rich;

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

/// Where a [`UiElement::Label`]'s text goes along its box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Left,
    Centre,
    Right,
}

/// How a [`UiElement::Menu`]'s rows look.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MenuLook {
    /// Rows under one another, the selected one lit.
    #[default]
    List,
    /// A button each, under one another.
    Buttons,
    /// A button each, side by side.
    Across,
    /// Lines to read, in columns where they are many; the last row is a
    /// button.
    Reference,
    /// Lines to read, nothing to pick.
    Text,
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
        lines: Vec<Rich>,
        size: u32, // Stored as integer pixels * 100 for exact comparison
    },
    /// A selectable menu with a title and rows.
    ///
    /// The menu is laid out at draw time, always whole on screen: a window
    /// sized to the content, a title bar, the rows as its `look` says, and
    /// the hint under them. More rows than fit are shown a page at a time,
    /// with buttons to turn it.
    /// Rows whose `dimmed` entry is true are drawn in a dimmed color (e.g. an
    /// unaffordable build row). What follows a tab in a row goes at its
    /// right end (a cost, a count, a key).
    Menu {
        anchor: Anchor,
        x: i32,
        y: u32,
        title: String,
        rows: Vec<Rich>,
        /// Whether each row is dimmed, parallel to `rows`.
        dimmed: Vec<bool>,
        selected: Option<usize>,
        size: u32, // Stored as integer pixels * 100 for exact comparison
        /// Whether the title bar has a close button (an "x" at its right).
        closable: bool,
        look: MenuLook,
        /// The keys it takes, small under the rows; empty for none.
        hint: String,
    },
    /// A box with its top left and bottom right corners cut off by `cut`
    /// pixels (all four, when it is no larger than that) and a 1 px line
    /// round it (`edge`, inside `rect`); `raised` with a soft shadow and a
    /// faint glow. Drawn by the shared
    /// parts (`widgets.rs`).
    Frame {
        rect: Rect,
        fill: theme::Rgba,
        edge: theme::Rgba,
        cut: u32,
        raised: bool,
    },
    /// A glowing plate, dial, line or the like ([`shape`]).
    Shape(shape::Shape),
    /// One line of text along `rect`, in the middle of its height, cut
    /// short with "…" where it would not fit. Words of it that are
    /// something in particular ([`widgets::Ink`]) are in that colour, the
    /// rest in `color`.
    Label {
        rect: Rect,
        align: Align,
        face: Face,
        size: u32, // Stored as integer pixels * 100 for exact comparison
        color: theme::Rgba,
        text: Rich,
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
        /// What its colours are multiplied by; `None` as it is.
        tint: Option<(u8, u8, u8)>,
    },
    /// A piece of a sprite's picture, all over `rect`, its colours
    /// multiplied by `tint`.
    Picture {
        rect: Rect,
        cell: crate::render::snapshot::Cell,
        tint: (u8, u8, u8),
    },
}

impl UiElement {
    /// The words of a line of text ([`UiElement::Text`] or a label).
    pub fn text(&self) -> Option<&str> {
        match self {
            UiElement::Text { text, .. } => Some(text),
            UiElement::Label { text, .. } => Some(text),
            _ => None,
        }
    }

    /// The words in it that are something in particular, in order.
    pub fn inked(&self) -> Vec<(widgets::Ink, &str)> {
        let lines = match self {
            UiElement::Label { text, .. } => std::slice::from_ref(text),
            UiElement::TextBlock { lines, .. } => lines,
            UiElement::Menu { rows, .. } => rows,
            _ => &[],
        };
        lines.iter().flat_map(Rich::words).collect()
    }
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
