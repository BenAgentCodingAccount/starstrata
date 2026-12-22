//! The quantity prompt used to split a stack ([`QuantityPrompt`]): a value
//! between 1 and the stack's size, set with keys or its buttons.

use super::*;

/// One of the prompt's buttons, in row order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptButton {
    /// One less.
    Less,
    /// The value itself: pressing it confirms, as OK does.
    Value,
    /// One more.
    More,
    /// The whole stack.
    All,
    /// Confirm the value.
    Ok,
}

impl PromptButton {
    /// Every button, in row order.
    pub const ALL: [PromptButton; 5] = [
        PromptButton::Less,
        PromptButton::Value,
        PromptButton::More,
        PromptButton::All,
        PromptButton::Ok,
    ];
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
///
/// Its rows are buttons ([`PromptButton`]): `Up`/`Down` (or the mouse)
/// select one and `Confirm` presses it; the selection starts on OK, so
/// Enter alone confirms the value.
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
    /// The selected button, as a row index into [`PromptButton::ALL`].
    pub selected: usize,
}

impl QuantityPrompt {
    /// Create a new prompt whose value starts at `max`.
    pub fn new(label: impl Into<String>, max: u16) -> Self {
        Self {
            label: label.into(),
            max,
            value: max,
            typed: false,
            selected: PromptButton::Ok as usize,
        }
    }

    /// Press `button`.
    pub fn press(&mut self, button: PromptButton) -> PromptEffect {
        match button {
            PromptButton::Less => self.handle(StarstrataInput::Left),
            PromptButton::More => self.handle(StarstrataInput::Right),
            PromptButton::All => {
                self.value = self.max;
                self.typed = false;
                PromptEffect::None
            }
            PromptButton::Value | PromptButton::Ok => PromptEffect::Confirm(self.value),
        }
    }

    /// The prompt's menu element, centred in a `win_w` x `win_h` window, its
    /// rows the buttons.
    pub fn element(&self, win_w: u32, win_h: u32) -> UiElement {
        let rows: Vec<String> = PromptButton::ALL
            .iter()
            .map(|button| match button {
                PromptButton::Less => "- 1".to_string(),
                PromptButton::Value => format!("{} / {}", self.value, self.max),
                PromptButton::More => "+ 1".to_string(),
                PromptButton::All => "All".to_string(),
                PromptButton::Ok => "OK".to_string(),
            })
            .collect();
        let n = rows.len();
        UiElement::Menu {
            anchor: Anchor::Center,
            x: (win_w / 2) as i32,
            y: win_h / 2,
            title: self.label.clone(),
            rows: super::widgets::plain_lines(rows),
            dimmed: vec![false; n],
            selected: Some(self.selected),
            size: 1800,
            closable: true,
            look: MenuLook::Across,
            hint: "Left/Right or 0-9: how many    Enter: OK    Esc: cancel".to_string(),
        }
    }

    /// Handle one input, returning the resulting prompt effect.
    pub fn handle(&mut self, input: StarstrataInput) -> PromptEffect {
        let n = PromptButton::ALL.len();
        match input {
            StarstrataInput::Up => {
                self.selected = (self.selected + n - 1) % n;
                PromptEffect::None
            }
            StarstrataInput::Down => {
                self.selected = (self.selected + 1) % n;
                PromptEffect::None
            }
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
            StarstrataInput::Confirm => self.press(PromptButton::ALL[self.selected.min(n - 1)]),
            StarstrataInput::Back => PromptEffect::Cancel,
            _ => PromptEffect::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(prompt.handle(StarstrataInput::Back), PromptEffect::Cancel);
    }

    #[test]
    fn buttons_change_the_value_and_ok_confirms() {
        let mut prompt = QuantityPrompt::new("Drop", 5);
        assert_eq!(prompt.press(PromptButton::Less), PromptEffect::None);
        assert_eq!(prompt.value, 4);
        prompt.press(PromptButton::Less);
        prompt.press(PromptButton::More);
        assert_eq!(prompt.value, 4);
        prompt.press(PromptButton::All);
        assert_eq!(prompt.value, 5);
        assert_eq!(prompt.press(PromptButton::Ok), PromptEffect::Confirm(5));
    }

    #[test]
    fn enter_presses_the_selected_button_which_starts_on_ok() {
        let mut prompt = QuantityPrompt::new("Drop", 5);
        // Down from OK wraps to the first button, "- 1".
        prompt.handle(StarstrataInput::Down);
        assert_eq!(prompt.handle(StarstrataInput::Confirm), PromptEffect::None);
        assert_eq!(prompt.value, 4);
        prompt.selected = PromptButton::Ok as usize;
        assert_eq!(
            prompt.handle(StarstrataInput::Confirm),
            PromptEffect::Confirm(4)
        );
    }

    #[test]
    fn the_element_shows_each_button_with_the_value() {
        let prompt = QuantityPrompt::new("Drop", 5);
        let UiElement::Menu { rows, selected, .. } = prompt.element(800, 600) else {
            panic!("a menu");
        };
        assert_eq!(rows, vec!["- 1", "5 / 5", "+ 1", "All", "OK"]);
        assert_eq!(selected, Some(PromptButton::Ok as usize));
    }
}
