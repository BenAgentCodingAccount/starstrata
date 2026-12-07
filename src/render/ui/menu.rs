//! Keyboard menus: the selection a menu keeps ([`MenuState`]) and the
//! quantity prompt used to split a stack ([`QuantityPrompt`]).

use super::*;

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

/// Effect of handling one input in the inventory screen.
///
/// Returned by [`InventoryScreen::handle`] and applied by the graphics loop in
/// `src/main.rs`: `Close` closes the screen, `Enqueue` queues a player command
/// (the screen stays open after a drop unless the prompt closes it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenEffect {
    /// No action taken.
    None,
    /// Screen should close.
    Close,
    /// Enqueue the given player command (e.g. `PlayerCommand::Drop { slot, count }`).
    Enqueue(crate::game::world::PlayerCommand),
}

/// Result of handling one input in the quantity prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptEffect {
    /// No action taken.
    None,
    /// The user confirmed a quantity.
    Confirm(u16),
    /// The user cancelled the prompt.
    Cancel,
}

/// A quantity prompt for splitting a stack.
///
/// `value` starts at `max`. `Left`/`Right` adjust it (clearing `typed`).
/// Digits replace (first) or append (later) and are clamped to `1..=max`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuantityPrompt {
    /// Prompt title shown above the value row.
    pub label: String,
    /// Maximum allowed value (the full stack size).
    pub max: u16,
    /// Currently selected quantity.
    pub value: u16,
    /// Whether at least one digit has been typed.
    typed: bool,
}

impl QuantityPrompt {
    /// Create a new prompt whose value starts at `max`.
    pub fn new(label: impl Into<String>, max: u16) -> Self {
        Self {
            label: label.into(),
            max,
            value: max,
            typed: false,
        }
    }

    /// Handle one input, returning the resulting prompt effect.
    pub fn handle(&mut self, input: StarstrataInput) -> PromptEffect {
        match input {
            StarstrataInput::Left => {
                self.value = self.value.saturating_sub(1).max(1);
                self.typed = false;
                PromptEffect::None
            }
            StarstrataInput::Right => {
                self.value = self.value.saturating_add(1).min(self.max);
                self.typed = false;
                PromptEffect::None
            }
            StarstrataInput::SlotKey(n) => {
                let d = (n + 1) % 10;
                if !self.typed {
                    self.value = d as u16;
                    self.typed = true;
                } else {
                    self.value = self.value.saturating_mul(10).saturating_add(d as u16);
                }
                self.value = self.value.clamp(1, self.max);
                PromptEffect::None
            }
            StarstrataInput::Confirm => PromptEffect::Confirm(self.value),
            StarstrataInput::Quit => PromptEffect::Cancel,
            _ => PromptEffect::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn quantity_prompt_starts_at_max() {
        let prompt = QuantityPrompt::new("Drop how many Ration?", 5);
        assert_eq!(prompt.value, 5);
        assert_eq!(prompt.max, 5);
    }

    #[test]
    fn quantity_prompt_right_at_max_stays() {
        let mut prompt = QuantityPrompt::new("Drop how many Ration?", 5);
        assert_eq!(prompt.handle(StarstrataInput::Right), PromptEffect::None);
        assert_eq!(prompt.value, 5);
    }

    #[test]
    fn quantity_prompt_left_ten_times_stops_at_one() {
        let mut prompt = QuantityPrompt::new("Drop how many Ration?", 5);
        prompt.value = 5;
        for _ in 0..10 {
            prompt.handle(StarstrataInput::Left);
        }
        assert_eq!(prompt.value, 1);
    }

    #[test]
    fn quantity_prompt_digits_then_clamp() {
        let mut prompt = QuantityPrompt::new("Drop how many Ration?", 5);
        prompt.handle(StarstrataInput::SlotKey(1)); // digit 2 -> 2
        prompt.handle(StarstrataInput::SlotKey(0)); // digit 1 -> 21 clamped to 5
        assert_eq!(prompt.value, 5);
    }

    #[test]
    fn quantity_prompt_single_digit() {
        let mut prompt = QuantityPrompt::new("Drop how many Ration?", 5);
        assert_eq!(
            prompt.handle(StarstrataInput::SlotKey(2)),
            PromptEffect::None
        ); // digit 3
        assert_eq!(prompt.value, 3);
    }

    #[test]
    fn quantity_prompt_confirm_returns_value() {
        let mut prompt = QuantityPrompt::new("Drop how many Ration?", 5);
        prompt.value = 4;
        assert_eq!(
            prompt.handle(StarstrataInput::Confirm),
            PromptEffect::Confirm(4)
        );
    }

    #[test]
    fn quantity_prompt_quit_returns_cancel() {
        let mut prompt = QuantityPrompt::new("Drop how many Ration?", 5);
        assert_eq!(prompt.handle(StarstrataInput::Quit), PromptEffect::Cancel);
    }
}
