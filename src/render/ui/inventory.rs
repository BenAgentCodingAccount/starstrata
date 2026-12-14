//! The inventory screen: the player's items, with drop and split.

use super::*;

/// The inventory screen: a menu plus an optional stack-splitting prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryScreen {
    /// The inventory menu and its selection.
    pub menu: MenuState,
    /// An open quantity prompt, if any, together with the `PersistId` of
    /// the item being split.
    pub prompt: Option<(u64, QuantityPrompt)>,
}

impl InventoryScreen {
    /// Open the inventory screen on `rows`, optionally selecting the row whose
    /// slot is `select_slot` (row 0 otherwise).
    pub fn open(rows: &[crate::render::snapshot::InventoryRow], select_slot: Option<u8>) -> Self {
        let mut menu = MenuState::new(rows.len());
        if let Some(slot) = select_slot {
            if let Some(idx) = rows.iter().position(|row| row.slot == slot) {
                menu.selected = idx;
            }
        }
        Self { menu, prompt: None }
    }

    /// Handle one input, returning the effect to apply.
    ///
    /// While a prompt is open, input goes to the prompt. Otherwise input
    /// navigates the menu or opens/closes the screen and the prompt.
    pub fn handle(
        &mut self,
        input: StarstrataInput,
        rows: &[crate::render::snapshot::InventoryRow],
    ) -> ScreenEffect {
        // Keep the menu length in sync with the current inventory and clamp the
        // selection so it always indexes a real row.
        self.menu.len = rows.len();
        if self.menu.len == 0 {
            self.menu.selected = 0;
        } else if self.menu.selected >= self.menu.len {
            self.menu.selected = self.menu.len - 1;
        }

        // Prompt open: input goes to the prompt.
        if let Some((item, mut prompt)) = self.prompt.take() {
            match prompt.handle(input) {
                PromptEffect::Confirm(value) => {
                    return ScreenEffect::Enqueue(crate::game::world::PlayerCommand::Drop {
                        item,
                        count: value,
                    });
                }
                PromptEffect::Cancel => return ScreenEffect::None,
                PromptEffect::None => {
                    self.prompt = Some((item, prompt));
                    return ScreenEffect::None;
                }
            }
        }

        // Prompt closed.
        match input {
            StarstrataInput::ToggleInventory | StarstrataInput::Back => ScreenEffect::Close,
            StarstrataInput::Confirm => {
                if rows.is_empty() {
                    ScreenEffect::None
                } else {
                    let row = &rows[self.menu.selected];
                    if row.count == 1 {
                        ScreenEffect::Enqueue(crate::game::world::PlayerCommand::Drop {
                            item: row.id,
                            count: 1,
                        })
                    } else {
                        let label = format!("Drop how many {}?", row.name);
                        self.prompt = Some((row.id, QuantityPrompt::new(label, row.count)));
                        ScreenEffect::None
                    }
                }
            }
            StarstrataInput::Up | StarstrataInput::Down => {
                self.menu.handle(input);
                ScreenEffect::None
            }
            StarstrataInput::SlotKey(s) => {
                if let Some(idx) = rows.iter().position(|row| row.slot == s) {
                    self.menu.selected = idx;
                }
                ScreenEffect::None
            }
            _ => ScreenEffect::None,
        }
    }

    /// Build the UI elements for this screen: the inventory menu, followed by
    /// the prompt menu (if a prompt is open) so it draws on top.
    pub fn elements(
        &self,
        rows: &[crate::render::snapshot::InventoryRow],
        win_w: u32,
        win_h: u32,
    ) -> Vec<UiElement> {
        let mut elements = vec![inventory_menu_element(
            rows,
            self.menu.selected,
            win_w,
            win_h,
        )];
        if let Some((_, prompt)) = &self.prompt {
            elements.push(prompt.element(win_w, win_h));
        }
        elements
    }
}

/// Format inventory rows for display in a menu.
///
/// Takes a slice of `InventoryRow` and returns a vector of formatted strings
/// like `"[1] Ration x5"`, indented two spaces per depth inside a
/// container. Row numbers are 1-based in the output.
/// Returns `["(empty)"]` if the input is empty.
pub fn inventory_menu_rows(rows: &[crate::render::snapshot::InventoryRow]) -> Vec<String> {
    if rows.is_empty() {
        vec!["(empty)".to_string()]
    } else {
        rows.iter().map(|row| row.label()).collect()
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
    let row_count = formatted_rows.len();
    UiElement::Menu {
        anchor: Anchor::Center,
        x: (win_w / 2) as i32,
        y: win_h / 2,
        title: "Inventory (Enter: drop, I/Esc: close)".to_string(),
        rows: formatted_rows,
        dimmed: vec![false; row_count],
        selected,
        size: 1800, // 18.0 * 100
        closable: true,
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
                id: 0,
                name: "Wrench".to_string(),
                count: 1,
                depth: 0,
            },
            InventoryRow {
                slot: 3,
                id: 3,
                name: "Ration".to_string(),
                count: 5,
                depth: 0,
            },
        ];
        let result = inventory_menu_rows(&rows);
        assert_eq!(result, vec!["[1] Wrench x1", "[4] Ration x5"]);
    }

    #[test]
    fn inventory_menu_rows_indent_by_depth() {
        let rows = vec![InventoryRow {
            slot: 4,
            id: 9,
            name: "Ration".to_string(),
            count: 2,
            depth: 2,
        }];
        assert_eq!(inventory_menu_rows(&rows), vec!["    [5] Ration x2"]);
    }

    #[test]
    fn inventory_menu_rows_empty() {
        let rows: Vec<InventoryRow> = vec![];
        let result = inventory_menu_rows(&rows);
        assert_eq!(result, vec!["(empty)"]);
    }

    #[test]
    fn inventory_menu_element_centers_on_window() {
        let rows = vec![
            crate::render::snapshot::InventoryRow {
                slot: 0,
                id: 0,
                name: "Wrench".to_string(),
                count: 1,
                depth: 0,
            },
            crate::render::snapshot::InventoryRow {
                slot: 3,
                id: 3,
                name: "Ration".to_string(),
                count: 5,
                depth: 0,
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
                ..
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
                ..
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

    fn ration_rows() -> Vec<crate::render::snapshot::InventoryRow> {
        vec![crate::render::snapshot::InventoryRow {
            slot: 0,
            id: 0,
            name: "Ration".to_string(),
            count: 5,
            depth: 0,
        }]
    }

    #[test]
    fn inventory_screen_confirm_count_one_enqueues_drop_one() {
        let rows = vec![crate::render::snapshot::InventoryRow {
            slot: 0,
            id: 0,
            name: "Wrench".to_string(),
            count: 1,
            depth: 0,
        }];
        let mut screen = InventoryScreen::open(&rows, None);
        assert_eq!(
            screen.handle(StarstrataInput::Confirm, &rows),
            ScreenEffect::Enqueue(crate::game::world::PlayerCommand::Drop { item: 0, count: 1 })
        );
        assert!(screen.prompt.is_none(), "no prompt should open for count 1");
        assert_eq!(
            screen.elements(&rows, 800, 600).len(),
            1,
            "still one menu only"
        );
    }

    #[test]
    fn inventory_screen_confirm_count_five_opens_prompt() {
        let rows = ration_rows(); // Ration x5
        let mut screen = InventoryScreen::open(&rows, None);
        assert_eq!(
            screen.handle(StarstrataInput::Confirm, &rows),
            ScreenEffect::None,
            "opening prompt returns None"
        );
        assert!(screen.prompt.is_some(), "prompt should open for count > 1");
        let elements = screen.elements(&rows, 800, 600);
        assert_eq!(elements.len(), 2, "inventory menu + prompt menu");
        match &elements[1] {
            UiElement::Menu { title, .. } => {
                assert!(
                    title.contains("Drop how many"),
                    "prompt titled with Drop how many"
                );
            }
            _ => panic!("expected prompt menu"),
        }
    }

    #[test]
    fn inventory_screen_prompt_left_then_confirm() {
        let rows = ration_rows(); // Ration x5, prompt starts at 5
        let mut screen = InventoryScreen::open(&rows, None);
        screen.handle(StarstrataInput::Confirm, &rows); // open prompt at value 5
        screen.handle(StarstrataInput::Left, &rows); // value 4
        screen.handle(StarstrataInput::Left, &rows); // value 3
        assert_eq!(
            screen.handle(StarstrataInput::Confirm, &rows),
            ScreenEffect::Enqueue(crate::game::world::PlayerCommand::Drop { item: 0, count: 3 })
        );
        assert_eq!(
            screen.elements(&rows, 800, 600).len(),
            1,
            "back to one menu"
        );
    }

    #[test]
    fn inventory_screen_quit_in_prompt_closes_only_prompt() {
        let rows = ration_rows();
        let mut screen = InventoryScreen::open(&rows, None);
        screen.handle(StarstrataInput::Confirm, &rows); // open prompt
        assert_eq!(
            screen.handle(StarstrataInput::Back, &rows),
            ScreenEffect::None,
            "Back closes prompt only"
        );
        assert!(screen.prompt.is_none());
        assert_eq!(
            screen.elements(&rows, 800, 600).len(),
            1,
            "inventory still open"
        );
    }

    #[test]
    fn inventory_screen_quit_in_inventory_closes() {
        let rows = ration_rows();
        let mut screen = InventoryScreen::open(&rows, None);
        assert_eq!(
            screen.handle(StarstrataInput::Back, &rows),
            ScreenEffect::Close
        );
    }

    #[test]
    fn inventory_screen_open_selects_slot() {
        let rows = vec![
            crate::render::snapshot::InventoryRow {
                slot: 0,
                id: 0,
                name: "Wrench".to_string(),
                count: 1,
                depth: 0,
            },
            crate::render::snapshot::InventoryRow {
                slot: 3,
                id: 3,
                name: "Ration".to_string(),
                count: 5,
                depth: 0,
            },
        ];
        let screen = InventoryScreen::open(&rows, Some(3));
        assert_eq!(screen.menu.selected, 1, "row with slot 3 selected");
    }
}
