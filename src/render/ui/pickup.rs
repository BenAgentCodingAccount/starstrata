//! The pick-up screen: the items at the player's feet, and what the pick-up
//! key does before any screen opens.

use super::*;

/// Result of handling one input in the pick-up screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickUpEffect {
    /// No action taken.
    None,
    /// Screen should close.
    Close,
    /// Enqueue the given player command.
    Enqueue(crate::game::world::PlayerCommand),
    /// Show a transient message to the player.
    Message(String),
}

/// How the pick-up list should start when G is pressed with no screen open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickUpStart {
    /// No items on the tile: do nothing.
    Nothing,
    /// Enqueue a pick-up command directly.
    Enqueue(crate::game::world::PlayerCommand),
    /// Show a message (e.g. "Inventory full").
    Message(String),
    /// Open the pick-up screen.
    Open(PickUpScreen),
}

/// Decides what happens when G is pressed with no screen open.
pub fn pick_up_pressed(rows: &[crate::render::snapshot::GroundItemRow]) -> PickUpStart {
    if rows.is_empty() {
        return PickUpStart::Nothing;
    }
    if rows.len() == 1 && rows[0].count == 1 {
        if rows[0].fits == 0 {
            return PickUpStart::Message("Inventory full".to_string());
        }
        return PickUpStart::Enqueue(crate::game::world::PlayerCommand::PickUp {
            item: rows[0].id,
            count: 1,
        });
    }
    PickUpStart::Open(PickUpScreen::open(rows))
}

/// Whether the pick-up screen is still needed.
///
/// Returns `false` when there are no ground items under the player (the menu
/// should close), and `true` otherwise. A failed pick-up (for example a full
/// inventory) leaves the items on the ground, so the screen stays open.
pub fn pick_up_screen_still_needed(rows: &[crate::render::snapshot::GroundItemRow]) -> bool {
    !rows.is_empty()
}

/// The pick-up screen: a menu of ground items plus an optional quantity prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickUpScreen {
    /// The ground-item menu and its selection.
    pub menu: MenuState,
    /// An open quantity prompt, if any, together with the item id being taken.
    pub prompt: Option<(u64, QuantityPrompt)>,
}

impl PickUpScreen {
    /// Open the pick-up screen on `rows`, selecting row 0.
    pub fn open(rows: &[crate::render::snapshot::GroundItemRow]) -> Self {
        Self {
            menu: MenuState::new(rows.len()),
            prompt: None,
        }
    }

    /// Handle one input, returning the effect to apply.
    ///
    /// While a prompt is open, input goes to the prompt. Otherwise input
    /// navigates the menu or opens/closes the screen and the prompt.
    pub fn handle(
        &mut self,
        input: StarstrataInput,
        rows: &[crate::render::snapshot::GroundItemRow],
    ) -> PickUpEffect {
        // Keep the menu length in sync with the current ground items and clamp
        // the selection so it always indexes a real row. When the rows become
        // empty, close the screen.
        self.menu.len = rows.len();
        if self.menu.len == 0 {
            self.menu.selected = 0;
            return PickUpEffect::Close;
        } else if self.menu.selected >= self.menu.len {
            self.menu.selected = self.menu.len - 1;
        }

        // Prompt open: input goes to the prompt.
        if let Some((item, mut prompt)) = self.prompt.take() {
            match prompt.handle(input) {
                PromptEffect::Confirm(value) => {
                    return PickUpEffect::Enqueue(crate::game::world::PlayerCommand::PickUp {
                        item,
                        count: value,
                    });
                }
                PromptEffect::Cancel => return PickUpEffect::None,
                PromptEffect::None => {
                    self.prompt = Some((item, prompt));
                    return PickUpEffect::None;
                }
            }
        }

        // Prompt closed.
        match input {
            StarstrataInput::PickUp | StarstrataInput::Quit => PickUpEffect::Close,
            StarstrataInput::Confirm => {
                let row = &rows[self.menu.selected];
                if row.fits == 0 {
                    PickUpEffect::Message("Inventory full".to_string())
                } else if row.count == 1 {
                    PickUpEffect::Enqueue(crate::game::world::PlayerCommand::PickUp {
                        item: row.id,
                        count: 1,
                    })
                } else {
                    let label = format!("Pick up how many {}? ({} here)", row.name, row.count);
                    self.prompt = Some((row.id, QuantityPrompt::new(label, row.fits)));
                    PickUpEffect::None
                }
            }
            StarstrataInput::Up | StarstrataInput::Down => {
                self.menu.handle(input);
                PickUpEffect::None
            }
            StarstrataInput::SlotKey(n) => {
                let n = n as usize;
                if n < rows.len() {
                    self.menu.selected = n;
                }
                PickUpEffect::None
            }
            _ => PickUpEffect::None,
        }
    }

    /// Build the UI elements for this screen: the ground-item menu, followed by
    /// the prompt menu (if a prompt is open) so it draws on top.
    pub fn elements(
        &self,
        rows: &[crate::render::snapshot::GroundItemRow],
        win_w: u32,
        win_h: u32,
    ) -> Vec<UiElement> {
        let formatted_rows: Vec<String> = rows
            .iter()
            .map(|row| format!("{} x{}", row.name, row.count))
            .collect();
        let selected = if rows.is_empty() {
            None
        } else {
            Some(self.menu.selected)
        };
        let row_count = formatted_rows.len();
        let mut elements = vec![UiElement::Menu {
            anchor: Anchor::Center,
            x: (win_w / 2) as i32,
            y: win_h / 2,
            title: "Pick up (Enter: take, G/Esc: close)".to_string(),
            rows: formatted_rows,
            dimmed: vec![false; row_count],
            selected,
            size: 1800,
        }];
        if let Some((_, prompt)) = &self.prompt {
            elements.push(UiElement::Menu {
                anchor: Anchor::Center,
                x: (win_w / 2) as i32,
                y: win_h / 2,
                title: format!("{} (Left/Right, 0-9, Enter, Esc)", prompt.label),
                rows: vec![format!("< {} / {} >", prompt.value, prompt.max)],
                dimmed: vec![false],
                selected: Some(0),
                size: 1800,
            });
        }
        elements
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::snapshot::GroundItemRow;

    fn ration_ground_row(id: u64, count: u16, fits: u16) -> GroundItemRow {
        GroundItemRow {
            id,
            name: "Ration".to_string(),
            count,
            fits,
        }
    }

    #[test]
    fn pick_up_pressed_no_rows_nothing() {
        assert_eq!(
            pick_up_pressed(&[]),
            PickUpStart::Nothing,
            "no rows → Nothing"
        );
    }

    #[test]
    fn pick_up_pressed_one_wrench_with_room_enqueues() {
        let rows = vec![GroundItemRow {
            id: 7,
            name: "Wrench".to_string(),
            count: 1,
            fits: 1,
        }];
        match pick_up_pressed(&rows) {
            PickUpStart::Enqueue(cmd) => {
                assert_eq!(
                    cmd,
                    crate::game::world::PlayerCommand::PickUp { item: 7, count: 1 }
                );
            }
            other => panic!("expected Enqueue, got {:?}", other),
        }
    }

    #[test]
    fn pick_up_pressed_one_wrench_inventory_full_message() {
        let rows = vec![GroundItemRow {
            id: 7,
            name: "Wrench".to_string(),
            count: 1,
            fits: 0,
        }];
        match pick_up_pressed(&rows) {
            PickUpStart::Message(text) => assert_eq!(text, "Inventory full"),
            other => panic!("expected Message, got {:?}", other),
        }
    }

    #[test]
    fn pick_up_pressed_one_ration_opens() {
        let rows = vec![ration_ground_row(7, 5, 5)];
        match pick_up_pressed(&rows) {
            PickUpStart::Open(screen) => {
                assert_eq!(screen.menu.len, 1);
                assert_eq!(screen.menu.selected, 0);
                assert!(screen.prompt.is_none());
            }
            other => panic!("expected Open, got {:?}", other),
        }
    }

    #[test]
    fn pick_up_pressed_two_single_items_opens() {
        let rows = vec![
            GroundItemRow {
                id: 7,
                name: "Wrench".to_string(),
                count: 1,
                fits: 1,
            },
            GroundItemRow {
                id: 9,
                name: "Wrench".to_string(),
                count: 1,
                fits: 1,
            },
        ];
        match pick_up_pressed(&rows) {
            PickUpStart::Open(_) => {}
            other => panic!("expected Open, got {:?}", other),
        }
    }

    #[test]
    fn pick_up_screen_still_needed_empty_rows_false() {
        assert!(!pick_up_screen_still_needed(&[]));
    }

    #[test]
    fn pick_up_screen_still_needed_one_row_true() {
        let rows = vec![ration_ground_row(7, 5, 5)];
        assert!(pick_up_screen_still_needed(&rows));
    }

    #[test]
    fn pickup_screen_confirm_opens_prompt_max_fits() {
        // Confirm on Ration x5 with fits 3 opens a prompt with max 3 and
        // value 3; the label contains "(5 here)".
        let rows = vec![ration_ground_row(7, 5, 3)];
        let mut screen = PickUpScreen::open(&rows);
        assert_eq!(
            screen.handle(StarstrataInput::Confirm, &rows),
            PickUpEffect::None,
            "opening prompt returns None"
        );
        assert!(screen.prompt.is_some(), "prompt should open");
        let (item, prompt) = screen.prompt.as_ref().unwrap();
        assert_eq!(*item, 7);
        assert_eq!(prompt.max, 3);
        assert_eq!(prompt.value, 3);
        assert!(prompt.label.contains("(5 here)"), "label: {}", prompt.label);

        let elements = screen.elements(&rows, 800, 600);
        assert_eq!(elements.len(), 2, "ground-item menu + prompt menu");
    }

    #[test]
    fn pickup_screen_confirm_then_enqueues() {
        let rows = vec![ration_ground_row(7, 5, 3)];
        let mut screen = PickUpScreen::open(&rows);
        screen.handle(StarstrataInput::Confirm, &rows); // open prompt (value 3)
        assert_eq!(
            screen.handle(StarstrataInput::Confirm, &rows),
            PickUpEffect::Enqueue(crate::game::world::PlayerCommand::PickUp { item: 7, count: 3 }),
            "confirming the prompt enqueues PickUp"
        );
    }

    #[test]
    fn pickup_screen_quit_in_prompt_closes_only_prompt() {
        let rows = vec![ration_ground_row(7, 5, 3)];
        let mut screen = PickUpScreen::open(&rows);
        screen.handle(StarstrataInput::Confirm, &rows); // open prompt
        assert_eq!(
            screen.handle(StarstrataInput::Quit, &rows),
            PickUpEffect::None,
            "Quit closes prompt only"
        );
        assert!(screen.prompt.is_none());
        // The inventory (ground-item) menu stays open.
        assert_eq!(screen.elements(&rows, 800, 600).len(), 1);
    }

    #[test]
    fn pickup_screen_quit_in_inventory_closes() {
        let rows = vec![ration_ground_row(7, 5, 3)];
        let mut screen = PickUpScreen::open(&rows);
        assert_eq!(
            screen.handle(StarstrataInput::Quit, &rows),
            PickUpEffect::Close,
            "Quit closes the screen"
        );
    }

    #[test]
    fn pickup_screen_handle_empty_rows_closes() {
        let mut screen = PickUpScreen::open(&[]);
        assert_eq!(
            screen.handle(StarstrataInput::Confirm, &[]),
            PickUpEffect::Close,
            "empty rows → Close"
        );
    }
}
