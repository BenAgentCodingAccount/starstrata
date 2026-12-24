//! Keyboard menus: the selection a menu keeps ([`MenuState`]).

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
    /// - `Back` (Esc) returns `Close`.
    /// - Every other input returns `None` and is **consumed**.
    pub fn handle(&mut self, input: StarstrataInput) -> MenuAction {
        if self.len == 0 {
            match input {
                StarstrataInput::Confirm => MenuAction::None,
                StarstrataInput::Back => MenuAction::Close,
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
                StarstrataInput::Back => MenuAction::Close,
                _ => MenuAction::None,
            }
        }
    }
}

/// The key that picks row `i`: 1 to 9, then 0; none past those.
pub fn row_key(i: usize) -> Option<char> {
    let n = u32::try_from(i + 1).ok()?;
    (n <= 10).then(|| char::from_digit(n % 10, 10)).flatten()
}

/// `label` with the key that picks row `i` at its right end.
pub fn with_key(label: &str, i: usize) -> super::widgets::Rich {
    match row_key(i) {
        Some(key) => format!("{label}\t{key}").into(),
        None => label.into(),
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
        let action = state.handle(StarstrataInput::Back);
        assert_eq!(action, MenuAction::Close);
    }

    #[test]
    fn menu_state_len_zero_does_not_panic() {
        let mut state = MenuState::new(0);
        // Should not panic: Confirm with no rows returns None.
        let action = state.handle(StarstrataInput::Confirm);
        assert_eq!(action, MenuAction::None);
        let action = state.handle(StarstrataInput::Back);
        assert_eq!(action, MenuAction::Close);
        let action = state.handle(StarstrataInput::Up);
        assert_eq!(action, MenuAction::None);
        let action = state.handle(StarstrataInput::Down);
        assert_eq!(action, MenuAction::None);
    }
}
