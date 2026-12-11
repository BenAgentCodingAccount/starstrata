//! Keys while a text field is open (the save name): they type instead of
//! acting. Presses (repeats too) give the typed characters; Backspace
//! deletes; Enter, Esc and the up and down arrows still work the menu.
//! Releases go through the usual key handling, so a key held when the
//! field opened is still let go.

use starstrata::render::StarstrataInput;
use winit::keyboard::{KeyCode, PhysicalKey};

use super::WinitInputHandler;

impl WinitInputHandler {
    /// A key press while a text field is open; `text` is what it types.
    pub(crate) fn on_text_key(&mut self, physical_key: PhysicalKey, text: Option<&str>) {
        use StarstrataInput as I;
        let control = match physical_key {
            PhysicalKey::Code(KeyCode::Escape) => Some(I::Back),
            PhysicalKey::Code(KeyCode::Enter | KeyCode::NumpadEnter) => Some(I::Confirm),
            PhysicalKey::Code(KeyCode::Backspace) => Some(I::TextBackspace),
            PhysicalKey::Code(KeyCode::ArrowUp) => Some(I::Up),
            PhysicalKey::Code(KeyCode::ArrowDown) => Some(I::Down),
            _ => None,
        };
        if let Some(input) = control {
            self.inputs.push(input);
            return;
        }
        let typed = text.unwrap_or_default().chars().filter(|c| !c.is_control());
        self.inputs.extend(typed.map(I::TextChar));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_type_and_controls_still_work_the_menu() {
        use StarstrataInput as I;
        let mut handler = WinitInputHandler {
            text_entry: true,
            ..WinitInputHandler::default()
        };
        let key = |code| PhysicalKey::Code(code);
        handler.on_text_key(key(KeyCode::KeyW), Some("w"));
        handler.on_text_key(key(KeyCode::KeyQ), Some("Q"));
        handler.on_text_key(key(KeyCode::Space), Some(" "));
        handler.on_text_key(key(KeyCode::Backspace), Some("\u{8}"));
        handler.on_text_key(key(KeyCode::ArrowDown), None);
        handler.on_text_key(key(KeyCode::Enter), Some("\r"));
        handler.on_text_key(key(KeyCode::Escape), Some("\u{1b}"));
        assert_eq!(
            handler.inputs,
            vec![
                I::TextChar('w'),
                I::TextChar('Q'),
                I::TextChar(' '),
                I::TextBackspace,
                I::Down,
                I::Confirm,
                I::Back,
            ]
        );
        assert!(handler.held_keys.is_empty(), "typing W does not walk");
    }
}
