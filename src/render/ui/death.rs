//! The death screen (`docs/design/medical.md`, decision 21): when nobody is
//! left alive the game stops on "Everyone is dead", offering to load a save, start
//! a new game or quit. It can't be closed: the game it covers is over.

use super::*;

/// Its rows, in order.
pub const DEATH_ROWS: [&str; 3] = ["Load save", "New game", "Quit"];

/// What picking a row of the death screen does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeathEffect {
    None,
    /// Open the list of saves to load one.
    LoadSave,
    /// Start a new game in place of this one.
    NewGame,
    /// Quit the game.
    Quit,
}

/// The open death screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeathScreen {
    pub menu: MenuState,
}

impl Default for DeathScreen {
    fn default() -> Self {
        Self {
            menu: MenuState::new(DEATH_ROWS.len()),
        }
    }
}

impl DeathScreen {
    /// Handle one input. Esc does nothing: there is no game to go back to.
    pub fn handle(&mut self, input: StarstrataInput) -> DeathEffect {
        match self.menu.handle(input) {
            MenuAction::Activate(0) => DeathEffect::LoadSave,
            MenuAction::Activate(1) => DeathEffect::NewGame,
            MenuAction::Activate(_) => DeathEffect::Quit,
            MenuAction::None | MenuAction::Close => DeathEffect::None,
        }
    }

    /// The menu, centred in a `win_w` x `win_h` window.
    pub fn element(&self, win_w: u32, win_h: u32) -> UiElement {
        UiElement::Menu {
            anchor: Anchor::Center,
            x: (win_w / 2) as i32,
            y: win_h / 2,
            title: "Everyone is dead".to_string(),
            rows: DEATH_ROWS.iter().map(|r| r.to_string()).collect(),
            dimmed: vec![false; DEATH_ROWS.len()],
            selected: Some(self.menu.selected),
            size: 1800,
            closable: false,
            look: MenuLook::Buttons,
            hint: String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_row_does_what_it_says_and_esc_does_nothing() {
        let mut screen = DeathScreen::default();
        assert_eq!(screen.handle(StarstrataInput::Back), DeathEffect::None);
        assert_eq!(
            screen.handle(StarstrataInput::Confirm),
            DeathEffect::LoadSave
        );
        screen.handle(StarstrataInput::Down);
        assert_eq!(
            screen.handle(StarstrataInput::Confirm),
            DeathEffect::NewGame
        );
        screen.handle(StarstrataInput::Down);
        assert_eq!(screen.handle(StarstrataInput::Confirm), DeathEffect::Quit);
    }

    #[test]
    fn it_is_a_centred_menu_without_a_close_button() {
        let UiElement::Menu {
            anchor,
            title,
            rows,
            closable,
            ..
        } = DeathScreen::default().element(800, 600)
        else {
            panic!("a menu");
        };
        assert_eq!(anchor, Anchor::Center);
        assert_eq!(title, "Everyone is dead");
        assert_eq!(rows, vec!["Load save", "New game", "Quit"]);
        assert!(!closable);
    }
}
