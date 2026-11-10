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
    /// World-space dots for the F4 path debug view.
    ///
    /// Drawn as squares at tile centers, transformed by the camera.
    WorldDots {
        tiles: Vec<(u32, u32)>,
        color: (u8, u8, u8, u8),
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
    /// - With `len == 0`, the selection stays at 0 and `Confirm` returns `None`
    ///   (there is no row to activate).
    /// - With `len > 0`, `Confirm` returns `Activate(selected)`.
    /// - `Quit` (Esc/Q) returns `Close`.
    /// - Every other input returns `None` and is **consumed**.
    pub fn handle(&mut self, input: StarstrataInput) -> MenuAction {
        if self.len == 0 {
            match input {
                StarstrataInput::Confirm => MenuAction::None,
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

/// Effect of handling one input in the inventory menu.
///
/// Returned by [`inventory_menu_input`] and applied by the graphics loop in
/// `src/main.rs`: `Close` closes the menu, `Enqueue` queues a player command
/// (the menu stays open after a drop).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuEffect {
    /// No action taken.
    None,
    /// Menu should close.
    Close,
    /// Enqueue the given player command (e.g. `PlayerCommand::Drop(slot)`).
    Enqueue(crate::game::world::PlayerCommand),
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

/// Handle one input for the inventory menu, returning the effect to apply.
///
/// Owns everything the inventory menu does with a single key press:
/// - `ToggleInventory` or `Quit` → `Close`.
/// - `Confirm` → `Enqueue(Drop(slot))` via [`inventory_activate`], or `None`
///   if `rows` is empty or the selected index is out of range.
/// - `Up` / `Down` → move the selection (via [`MenuState::handle`]) → `None`.
/// - `SlotKey(s)` → set `selected` to the index of the row whose `slot == s`
///   and return `None`. If no row has that slot, nothing changes. Never enqueues.
/// - Anything else → `None`.
///
/// Before handling, `menu.len` is synced to `rows.len()` and `selected` is
/// clamped to `len - 1` (or `0` when empty), so a stale length can never pick
/// the wrong slot.
pub fn inventory_menu_input(
    menu: &mut MenuState,
    input: StarstrataInput,
    rows: &[crate::render::snapshot::InventoryRow],
) -> MenuEffect {
    // Sync the (possibly stale) menu length to the current inventory and clamp
    // the selection so it always indexes a real row.
    menu.len = rows.len();
    if menu.len == 0 {
        menu.selected = 0;
    } else if menu.selected >= menu.len {
        menu.selected = menu.len - 1;
    }

    match input {
        StarstrataInput::ToggleInventory | StarstrataInput::Quit => MenuEffect::Close,
        StarstrataInput::Confirm => match inventory_activate(rows, menu.selected) {
            Some(cmd) => MenuEffect::Enqueue(cmd),
            None => MenuEffect::None,
        },
        StarstrataInput::Up | StarstrataInput::Down => {
            menu.handle(input);
            MenuEffect::None
        }
        StarstrataInput::SlotKey(s) => {
            // Find the row with the matching slot and select it.
            if let Some(idx) = rows.iter().position(|row| row.slot == s) {
                menu.selected = idx;
            }
            MenuEffect::None
        }
        _ => MenuEffect::None,
    }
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
        // Should not panic: Confirm with no rows returns None.
        let action = state.handle(StarstrataInput::Confirm);
        assert_eq!(action, MenuAction::None);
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

    fn wrench_ration_rows() -> Vec<crate::render::snapshot::InventoryRow> {
        vec![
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
        ]
    }

    #[test]
    fn inventory_menu_input_confirm_enqueues_drop() {
        let rows = wrench_ration_rows();
        let mut menu = MenuState::new(2);
        menu.selected = 1;
        let effect = inventory_menu_input(&mut menu, StarstrataInput::Confirm, &rows);
        assert_eq!(
            effect,
            MenuEffect::Enqueue(crate::game::world::PlayerCommand::Drop(3))
        );
    }

    #[test]
    fn inventory_menu_input_toggle_inventory_closes() {
        let rows = wrench_ration_rows();
        let mut menu = MenuState::new(2);
        let effect = inventory_menu_input(&mut menu, StarstrataInput::ToggleInventory, &rows);
        assert_eq!(effect, MenuEffect::Close);
    }

    #[test]
    fn inventory_menu_input_quit_closes() {
        let rows = wrench_ration_rows();
        let mut menu = MenuState::new(2);
        let effect = inventory_menu_input(&mut menu, StarstrataInput::Quit, &rows);
        assert_eq!(effect, MenuEffect::Close);
    }

    #[test]
    fn inventory_menu_input_confirm_empty_rows_none() {
        let rows: Vec<crate::render::snapshot::InventoryRow> = vec![];
        let mut menu = MenuState::new(0);
        let effect = inventory_menu_input(&mut menu, StarstrataInput::Confirm, &rows);
        assert_eq!(effect, MenuEffect::None);
    }

    #[test]
    fn inventory_menu_input_down_then_confirm_next_row() {
        let rows = wrench_ration_rows();
        let mut menu = MenuState::new(2);
        // Move selection from row 0 (slot 0) to row 1 (slot 3).
        let _ = inventory_menu_input(&mut menu, StarstrataInput::Down, &rows);
        assert_eq!(menu.selected, 1);
        let effect = inventory_menu_input(&mut menu, StarstrataInput::Confirm, &rows);
        assert_eq!(
            effect,
            MenuEffect::Enqueue(crate::game::world::PlayerCommand::Drop(3))
        );
    }

    #[test]
    fn inventory_menu_input_stale_len_clamped_to_last_row() {
        // menu thinks there are 5 rows but only 2 exist; selected=4 is stale.
        let rows = wrench_ration_rows();
        let mut menu = MenuState::new(5);
        menu.selected = 4;
        let effect = inventory_menu_input(&mut menu, StarstrataInput::Confirm, &rows);
        // Clamped to the last real row (slot 3), not None.
        assert_eq!(
            effect,
            MenuEffect::Enqueue(crate::game::world::PlayerCommand::Drop(3))
        );
    }

    #[test]
    fn inventory_menu_input_slotkey_selects_row() {
        // with rows for slots [0, 3, 4], SlotKey(3) selects index 1 and returns None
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
            InventoryRow {
                slot: 4,
                name: "Battery".to_string(),
                count: 2,
            },
        ];
        let mut menu = MenuState::new(3);
        menu.selected = 0;

        let effect = inventory_menu_input(&mut menu, StarstrataInput::SlotKey(3), &rows);
        assert_eq!(effect, MenuEffect::None);
        assert_eq!(
            menu.selected, 1,
            "SlotKey(3) should select row with slot 3 (index 1)"
        );
    }

    #[test]
    fn inventory_menu_input_slotkey_no_such_row_unchanged() {
        // SlotKey(7) (no such row) leaves selected unchanged
        let rows = wrench_ration_rows(); // slots 0 and 3
        let mut menu = MenuState::new(2);
        menu.selected = 0;

        let effect = inventory_menu_input(&mut menu, StarstrataInput::SlotKey(7), &rows);
        assert_eq!(effect, MenuEffect::None);
        assert_eq!(menu.selected, 0, "SlotKey(7) should not change selection");
    }

    #[test]
    fn inventory_menu_input_slotkey_never_enqueues() {
        // SlotKey never returns Enqueue
        let rows = wrench_ration_rows();
        let mut menu = MenuState::new(2);
        menu.selected = 0;

        let effect = inventory_menu_input(&mut menu, StarstrataInput::SlotKey(0), &rows);
        assert_ne!(
            effect,
            MenuEffect::Enqueue(crate::game::world::PlayerCommand::Drop(0))
        );
    }
}
