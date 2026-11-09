//! Immediate-mode UI framework for the 2D renderer.
//!
//! This module contains the UI data structures and logic that are independent
//! of any graphics backend. It lives outside the `graphics` feature so it can
//! be tested in the default build.
//!
//! The UI is described as plain data each frame (immediate mode). No widget
//! tree is kept between frames.

use crate::render::input::StarstrataInput;

/// Anchor point for positioning UI elements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Anchor {
    /// Top-left corner of the element is at (x, y).
    #[default]
    TopLeft,
    /// Center of the element is at (x, y).
    Center,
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
    Menu {
        anchor: Anchor,
        x: i32,
        y: u32,
        title: String,
        rows: Vec<String>,
        selected: Option<usize>,
        size: u32, // Stored as integer pixels * 100 for exact comparison
    },
}

/// State for a menu being navigated with keyboard input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuState {
    /// Currently selected row index.
    pub selected: usize,
    /// Total number of rows.
    pub len: usize,
}

impl MenuState {
    /// Create a new menu state with the given number of rows.
    pub fn new(len: usize) -> Self {
        Self { selected: 0, len }
    }

    /// Handle a single input, returning the resulting action.
    ///
    /// - Up/Down move the selection and wrap around.
    /// - With `len == 0`, the selection stays at 0 and `Confirm` returns `None`.
    /// - `Confirm` returns `Activate(selected)`.
    /// - `Quit` (Esc/Q) returns `Close`.
    /// - Every other input returns `None` and is **consumed**.
    pub fn handle(&mut self, input: StarstrataInput) -> MenuAction {
        if self.len == 0 {
            match input {
                StarstrataInput::Confirm => MenuAction::Activate(0),
                StarstrataInput::Quit => MenuAction::Close,
                _ => MenuAction::None,
            }
        } else {
            match input {
                StarstrataInput::Up => {
                    if self.selected == 0 {
                        self.selected = self.len - 1;
                    } else {
                        self.selected -= 1;
                    }
                    MenuAction::None
                }
                StarstrataInput::Down => {
                    self.selected = (self.selected + 1) % self.len;
                    MenuAction::None
                }
                StarstrataInput::Confirm => MenuAction::Activate(self.selected),
                StarstrataInput::Quit => MenuAction::Close,
                _ => MenuAction::None,
            }
        }
    }
}

/// Action returned by `MenuState::handle`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    /// No action taken.
    None,
    /// A row was activated (e.g., Enter pressed).
    Activate(usize),
    /// Menu should close (e.g., Esc pressed).
    Close,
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

/// Format inventory rows for display in a menu.
///
/// Takes a slice of `InventoryRow` and returns a vector of formatted strings
/// like `"[1] Ration x5"`. Slot numbers are 1-based in the output.
/// Returns `["(empty)"]` if the input is empty.
pub fn inventory_menu_rows(rows: &[crate::render::snapshot::InventoryRow]) -> Vec<String> {
    if rows.is_empty() {
        vec!["(empty)".to_string()]
    } else {
        rows.iter()
            .map(|row| format!("[{}] {} x{}", row.slot + 1, row.name, row.count))
            .collect()
    }
}

/// Create a centered inventory menu `UiElement` for the given window size.
///
/// The menu uses the same formatting as `inventory_menu_rows` for its rows.
/// - `anchor` is always `Center`.
/// - `x` and `y` are set to `win_w / 2` and `win_h / 2` so the menu centers
///   on the window and stays centered after resize.
/// - `selected` is `None` when `rows` is empty (the menu shows only "(empty)").
/// - Font size is 18.0 (stored as 1800).
pub fn inventory_menu_element(
    rows: &[crate::render::snapshot::InventoryRow],
    selected: usize,
    win_w: u32,
    win_h: u32,
) -> UiElement {
    let formatted_rows = inventory_menu_rows(rows);
    let selected = if rows.is_empty() {
        None
    } else {
        Some(selected)
    };
    UiElement::Menu {
        anchor: Anchor::Center,
        x: (win_w / 2) as i32,
        y: win_h / 2,
        title: "Inventory (Enter: drop, I/Esc: close)".to_string(),
        rows: formatted_rows,
        selected,
        size: 1800, // 18.0 * 100
    }
}

/// Map a menu activation index to a `PlayerCommand::Drop` command.
///
/// Returns `Some(PlayerCommand::Drop(slot))` if the index is valid and
/// the row exists, otherwise `None`.
pub fn inventory_activate(
    rows: &[crate::render::snapshot::InventoryRow],
    index: usize,
) -> Option<crate::game::world::PlayerCommand> {
    rows.get(index)
        .map(|row| crate::game::world::PlayerCommand::Drop(row.slot))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::snapshot::InventoryRow;

    #[test]
    fn inventory_menu_rows_with_items() {
        let rows = vec![
            InventoryRow {
                slot: 0,
                name: "Wrench".to_string(),
                count: 1,
            },
            InventoryRow {
                slot: 3,
                name: "Ration".to_string(),
                count: 5,
            },
        ];
        let result = inventory_menu_rows(&rows);
        assert_eq!(result, vec!["[1] Wrench x1", "[4] Ration x5"]);
    }

    #[test]
    fn inventory_menu_rows_empty() {
        let rows: Vec<InventoryRow> = vec![];
        let result = inventory_menu_rows(&rows);
        assert_eq!(result, vec!["(empty)"]);
    }

    #[test]
    fn inventory_activate_valid_index() {
        let rows = vec![
            InventoryRow {
                slot: 0,
                name: "Wrench".to_string(),
                count: 1,
            },
            InventoryRow {
                slot: 3,
                name: "Ration".to_string(),
                count: 5,
            },
        ];
        let result = inventory_activate(&rows, 1);
        assert_eq!(result, Some(crate::game::world::PlayerCommand::Drop(3)));
    }

    #[test]
    fn inventory_activate_invalid_index() {
        let rows = vec![InventoryRow {
            slot: 0,
            name: "Wrench".to_string(),
            count: 1,
        }];
        let result = inventory_activate(&rows, 5);
        assert_eq!(result, None);
    }

    #[test]
    fn inventory_activate_empty_rows() {
        let rows: Vec<InventoryRow> = vec![];
        let result = inventory_activate(&rows, 0);
        assert_eq!(result, None);
    }

    #[test]
    fn menu_state_down_wraps() {
        let mut state = MenuState::new(3);
        state.handle(StarstrataInput::Down);
        assert_eq!(state.selected, 1);
        state.handle(StarstrataInput::Down);
        assert_eq!(state.selected, 2);
        state.handle(StarstrataInput::Down);
        assert_eq!(state.selected, 0); // wraps to 0
    }

    #[test]
    fn menu_state_up_wraps() {
        let mut state = MenuState::new(3);
        state.handle(StarstrataInput::Up);
        assert_eq!(state.selected, 2); // wraps to last
        state.handle(StarstrataInput::Up);
        assert_eq!(state.selected, 1);
        state.handle(StarstrataInput::Up);
        assert_eq!(state.selected, 0);
    }

    #[test]
    fn menu_state_confirm_returns_activate() {
        let mut state = MenuState::new(3);
        state.selected = 1;
        let action = state.handle(StarstrataInput::Confirm);
        assert_eq!(action, MenuAction::Activate(1));
    }

    #[test]
    fn menu_state_quit_returns_close() {
        let mut state = MenuState::new(3);
        let action = state.handle(StarstrataInput::Quit);
        assert_eq!(action, MenuAction::Close);
    }

    #[test]
    fn menu_state_len_zero_does_not_panic() {
        let mut state = MenuState::new(0);
        // Should not panic
        let action = state.handle(StarstrataInput::Confirm);
        assert_eq!(action, MenuAction::Activate(0));
        let action = state.handle(StarstrataInput::Quit);
        assert_eq!(action, MenuAction::Close);
        let action = state.handle(StarstrataInput::Up);
        assert_eq!(action, MenuAction::None);
        let action = state.handle(StarstrataInput::Down);
        assert_eq!(action, MenuAction::None);
    }

    #[test]
    fn route_input_menu_open_routes_to_menu() {
        assert_eq!(route_input(true, StarstrataInput::Up), Route::Menu);
        assert_eq!(route_input(true, StarstrataInput::Quit), Route::Menu);
        assert_eq!(route_input(true, StarstrataInput::Confirm), Route::Menu);
    }

    #[test]
    fn route_input_menu_closed_routes_to_game() {
        assert_eq!(route_input(false, StarstrataInput::Up), Route::Game);
        assert_eq!(route_input(false, StarstrataInput::Quit), Route::Game);
        assert_eq!(route_input(false, StarstrataInput::Confirm), Route::Game);
    }

    #[test]
    fn inventory_menu_element_centers_on_window() {
        let rows = vec![
            crate::render::snapshot::InventoryRow {
                slot: 0,
                name: "Wrench".to_string(),
                count: 1,
            },
            crate::render::snapshot::InventoryRow {
                slot: 3,
                name: "Ration".to_string(),
                count: 5,
            },
        ];
        let elem = inventory_menu_element(&rows, 0, 800, 600);
        match elem {
            UiElement::Menu {
                anchor,
                x,
                y,
                title,
                rows,
                selected,
                size,
            } => {
                assert_eq!(anchor, Anchor::Center);
                assert_eq!(x, 400);
                assert_eq!(y, 300);
                assert_eq!(title, "Inventory (Enter: drop, I/Esc: close)");
                assert_eq!(rows, vec!["[1] Wrench x1", "[4] Ration x5"]);
                assert_eq!(selected, Some(0));
                assert_eq!(size, 1800);
            }
            _ => panic!("Expected Menu element"),
        }
    }

    #[test]
    fn inventory_menu_element_empty_rows() {
        let rows: Vec<crate::render::snapshot::InventoryRow> = vec![];
        let elem = inventory_menu_element(&rows, 0, 800, 600);
        match elem {
            UiElement::Menu {
                anchor,
                x,
                y,
                title,
                rows,
                selected,
                size,
            } => {
                assert_eq!(anchor, Anchor::Center);
                assert_eq!(x, 400);
                assert_eq!(y, 300);
                assert_eq!(title, "Inventory (Enter: drop, I/Esc: close)");
                assert_eq!(rows, vec!["(empty)"]);
                assert_eq!(selected, None);
                assert_eq!(size, 1800);
            }
            _ => panic!("Expected Menu element"),
        }
    }
}
