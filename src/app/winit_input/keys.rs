//! Keys: which input a key gives, and the movement and zoom keys tracked
//! while held.
//!
//! - WASD walk; an arrow turns once per press. Shift with either pans.
//! - While a menu is open, WASD and the arrows navigate it (repeats too).
//! - `=` and `-` zoom while held. Other keys act once per press.

use starstrata::render::StarstrataInput;
use winit::event::ElementState;
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};

use super::WinitInputHandler;

/// `pan` with Shift, `plain` without.
fn shifted(shift: bool, pan: StarstrataInput, plain: StarstrataInput) -> StarstrataInput {
    if shift {
        pan
    } else {
        plain
    }
}

/// Map a physical key and modifiers to an input.
/// Takes plain arguments so tests need no winit `KeyEvent`.
pub(crate) fn map_key(
    physical_key: PhysicalKey,
    modifiers: ModifiersState,
) -> Option<StarstrataInput> {
    use StarstrataInput as I;
    let shift = modifiers.shift_key();
    let PhysicalKey::Code(code) = physical_key else {
        return None;
    };
    Some(match code {
        KeyCode::KeyW => shifted(shift, I::PanUp, I::Up),
        KeyCode::ArrowUp => shifted(shift, I::PanUp, I::FaceUp),
        KeyCode::KeyS => shifted(shift, I::PanDown, I::Down),
        KeyCode::ArrowDown => shifted(shift, I::PanDown, I::FaceDown),
        KeyCode::KeyA => shifted(shift, I::PanLeft, I::Left),
        KeyCode::ArrowLeft => shifted(shift, I::PanLeft, I::FaceLeft),
        KeyCode::KeyD => shifted(shift, I::PanRight, I::Right),
        KeyCode::ArrowRight => shifted(shift, I::PanRight, I::FaceRight),
        KeyCode::KeyQ | KeyCode::Escape => I::Quit,
        KeyCode::Space | KeyCode::Period => I::Skip,
        KeyCode::Equal => I::ZoomIn,
        KeyCode::Minus => I::ZoomOut,
        KeyCode::Enter => I::Confirm,
        KeyCode::F3 => I::ToggleDebugOverlay,
        KeyCode::KeyG => I::PickUp,
        KeyCode::KeyE => I::Interact,
        KeyCode::KeyB => I::Build,
        KeyCode::KeyI => I::ToggleInventory,
        KeyCode::F4 => I::TogglePathDebug,
        KeyCode::F5 => I::CycleAtmosOverlay,
        KeyCode::F6 => I::ToggleLighting,
        KeyCode::F7 => I::DebugBoardNextGrid,
        KeyCode::PageUp => I::ClimbUp,
        KeyCode::PageDown => I::ClimbDown,
        KeyCode::Digit1 => I::SlotKey(0),
        KeyCode::Digit2 => I::SlotKey(1),
        KeyCode::Digit3 => I::SlotKey(2),
        KeyCode::Digit4 => I::SlotKey(3),
        KeyCode::Digit5 => I::SlotKey(4),
        KeyCode::Digit6 => I::SlotKey(5),
        KeyCode::Digit7 => I::SlotKey(6),
        KeyCode::Digit8 => I::SlotKey(7),
        KeyCode::Digit9 => I::SlotKey(8),
        KeyCode::Digit0 => I::SlotKey(9),
        _ => return None,
    })
}

fn is_movement_key(code: KeyCode) -> bool {
    matches!(
        code,
        KeyCode::KeyW
            | KeyCode::ArrowUp
            | KeyCode::KeyS
            | KeyCode::ArrowDown
            | KeyCode::KeyA
            | KeyCode::ArrowLeft
            | KeyCode::KeyD
            | KeyCode::ArrowRight
    )
}

fn is_zoom_key(code: KeyCode) -> bool {
    matches!(code, KeyCode::Equal | KeyCode::Minus)
}

/// The walk (or, with Shift, pan) input of a movement key.
fn movement_input(code: KeyCode, shift: bool) -> Option<StarstrataInput> {
    use StarstrataInput as I;
    Some(match code {
        KeyCode::KeyW | KeyCode::ArrowUp => shifted(shift, I::PanUp, I::Up),
        KeyCode::KeyS | KeyCode::ArrowDown => shifted(shift, I::PanDown, I::Down),
        KeyCode::KeyA | KeyCode::ArrowLeft => shifted(shift, I::PanLeft, I::Left),
        KeyCode::KeyD | KeyCode::ArrowRight => shifted(shift, I::PanRight, I::Right),
        _ => return None,
    })
}

/// The turn input of an arrow key; `None` for any other key.
fn face_input(code: KeyCode) -> Option<StarstrataInput> {
    match code {
        KeyCode::ArrowUp => Some(StarstrataInput::FaceUp),
        KeyCode::ArrowDown => Some(StarstrataInput::FaceDown),
        KeyCode::ArrowLeft => Some(StarstrataInput::FaceLeft),
        KeyCode::ArrowRight => Some(StarstrataInput::FaceRight),
        _ => None,
    }
}

/// Remove `code` from a held set, and move "last pressed" to another held
/// key if it was `code`.
fn release(
    held: &mut std::collections::HashSet<KeyCode>,
    last: &mut Option<KeyCode>,
    code: KeyCode,
) {
    held.remove(&code);
    if *last == Some(code) {
        *last = held.iter().next().copied();
    }
}

impl WinitInputHandler {
    /// Handle a keyboard event.
    pub(crate) fn on_key(&mut self, event: &winit::event::KeyEvent) {
        self.on_key_inner(
            event.physical_key,
            event.state,
            event.repeat,
            self.modifiers,
        );
    }

    /// The key handler, with plain arguments so tests can call it.
    pub(crate) fn on_key_inner(
        &mut self,
        physical_key: PhysicalKey,
        state: ElementState,
        repeat: bool,
        modifiers: ModifiersState,
    ) {
        let code = match physical_key {
            PhysicalKey::Code(code) if is_movement_key(code) => {
                self.on_movement_key(code, state, repeat, modifiers);
                return;
            }
            PhysicalKey::Code(code) if is_zoom_key(code) => {
                self.on_zoom_key(code, state);
                return;
            }
            _ => physical_key,
        };
        // Other keys act once per press, never on repeats.
        if state == ElementState::Pressed && !repeat {
            if let Some(input) = map_key(code, modifiers) {
                self.inputs.push(input);
            }
        }
    }

    fn on_movement_key(
        &mut self,
        code: KeyCode,
        state: ElementState,
        repeat: bool,
        modifiers: ModifiersState,
    ) {
        match state {
            ElementState::Pressed => {
                self.held_keys.insert(code);
                if self.menu_open {
                    // Menu navigation: always the plain direction, repeats
                    // included, never Shift's pan.
                    self.inputs.extend(movement_input(code, false));
                    return;
                }
                match face_input(code) {
                    // An arrow without Shift turns once per press.
                    Some(face) if !modifiers.shift_key() => {
                        if !repeat {
                            self.inputs.push(face);
                        }
                    }
                    // WASD, and Shift+arrow (pan), are held keys.
                    _ => {
                        self.pressed_movement_keys.insert(code);
                        self.last_pressed_movement_key = Some(code);
                    }
                }
            }
            ElementState::Released => {
                self.held_keys.remove(&code);
                // Released even while a menu is open, so a key held while
                // the menu opened doesn't stick.
                release(
                    &mut self.pressed_movement_keys,
                    &mut self.last_pressed_movement_key,
                    code,
                );
            }
        }
    }

    fn on_zoom_key(&mut self, code: KeyCode, state: ElementState) {
        match state {
            ElementState::Pressed => {
                self.pressed_zoom_keys.insert(code);
                self.last_pressed_zoom_key = Some(code);
            }
            ElementState::Released => {
                release(
                    &mut self.pressed_zoom_keys,
                    &mut self.last_pressed_zoom_key,
                    code,
                );
            }
        }
    }

    /// The input of the most recently pressed movement key still held: a
    /// walk for WASD, a pan with Shift. A held arrow without Shift gives
    /// nothing (arrows turn once per press).
    pub(crate) fn take_held_movement(&mut self) -> Vec<StarstrataInput> {
        let Some(code) = self.last_pressed_movement_key else {
            return Vec::new();
        };
        if !self.pressed_movement_keys.contains(&code) {
            return Vec::new();
        }
        let shift = self.modifiers.shift_key();
        if !shift && face_input(code).is_some() {
            return Vec::new();
        }
        movement_input(code, shift).into_iter().collect()
    }

    /// The zoom input of the most recently pressed zoom key still held.
    pub(crate) fn take_held_zoom(&mut self) -> Vec<StarstrataInput> {
        let held = self
            .last_pressed_zoom_key
            .filter(|code| self.pressed_zoom_keys.contains(code));
        match held {
            Some(KeyCode::Equal) => vec![StarstrataInput::ZoomIn],
            Some(KeyCode::Minus) => vec![StarstrataInput::ZoomOut],
            _ => Vec::new(),
        }
    }
}
