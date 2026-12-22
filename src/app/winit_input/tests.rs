//! Key handling tests: the menu routing, held keys, turns and pans.

use super::keys::map_key;
use super::*;
use winit::keyboard::{KeyCode, ModifiersState};

#[test]
fn map_key_digit1_is_slotkey_0() {
    let input = map_key(
        winit::keyboard::PhysicalKey::Code(KeyCode::Digit1),
        ModifiersState::empty(),
    );
    assert_eq!(input, Some(StarstrataInput::SlotKey(0)));
}

#[test]
fn map_key_digit0_is_slotkey_9() {
    let input = map_key(
        winit::keyboard::PhysicalKey::Code(KeyCode::Digit0),
        ModifiersState::empty(),
    );
    assert_eq!(input, Some(StarstrataInput::SlotKey(9)));
}

#[test]
fn on_key_menu_open_arrow_down_pushes_down() {
    let mut handler = WinitInputHandler {
        menu_open: true,
        ..Default::default()
    };

    handler.on_key_inner(
        winit::keyboard::PhysicalKey::Code(KeyCode::ArrowDown),
        winit::event::ElementState::Pressed,
        false,
        ModifiersState::empty(),
    );

    assert_eq!(handler.inputs, vec![StarstrataInput::Down]);
    assert!(handler.pressed_movement_keys.is_empty());
}

#[test]
fn on_key_menu_open_arrow_down_repeat_pushes_down() {
    let mut handler = WinitInputHandler {
        menu_open: true,
        ..Default::default()
    };

    // First press
    handler.on_key_inner(
        winit::keyboard::PhysicalKey::Code(KeyCode::ArrowDown),
        winit::event::ElementState::Pressed,
        false,
        ModifiersState::empty(),
    );

    // Repeat event
    handler.on_key_inner(
        winit::keyboard::PhysicalKey::Code(KeyCode::ArrowDown),
        winit::event::ElementState::Pressed,
        true,
        ModifiersState::empty(),
    );

    assert_eq!(
        handler.inputs,
        vec![StarstrataInput::Down, StarstrataInput::Down]
    );
    assert!(handler.pressed_movement_keys.is_empty());
}

#[test]
fn on_key_menu_open_key_w_pushes_up() {
    let mut handler = WinitInputHandler {
        menu_open: true,
        ..Default::default()
    };

    handler.on_key_inner(
        winit::keyboard::PhysicalKey::Code(KeyCode::KeyW),
        winit::event::ElementState::Pressed,
        false,
        ModifiersState::empty(),
    );

    assert_eq!(handler.inputs, vec![StarstrataInput::Up]);
    assert!(handler.pressed_movement_keys.is_empty());
}

#[test]
fn on_key_menu_open_arrow_left_pushes_left() {
    let mut handler = WinitInputHandler {
        menu_open: true,
        ..Default::default()
    };

    handler.on_key_inner(
        winit::keyboard::PhysicalKey::Code(KeyCode::ArrowLeft),
        winit::event::ElementState::Pressed,
        false,
        ModifiersState::empty(),
    );

    assert_eq!(handler.inputs, vec![StarstrataInput::Left]);
    assert!(handler.pressed_movement_keys.is_empty());
}

#[test]
fn in_an_arrows_only_menu_a_and_d_do_nothing() {
    let mut handler = WinitInputHandler {
        menu_open: true,
        arrows_only: true,
        ..Default::default()
    };
    use KeyCode as K;
    for code in [K::KeyA, K::KeyD, K::ArrowLeft, K::ArrowRight, K::KeyW] {
        handler.on_key_inner(
            winit::keyboard::PhysicalKey::Code(code),
            winit::event::ElementState::Pressed,
            false,
            ModifiersState::empty(),
        );
    }
    use StarstrataInput as I;
    assert_eq!(handler.inputs, vec![I::Left, I::Right, I::Up]);
}

#[test]
fn on_key_menu_open_arrow_right_pushes_right() {
    let mut handler = WinitInputHandler {
        menu_open: true,
        ..Default::default()
    };

    handler.on_key_inner(
        winit::keyboard::PhysicalKey::Code(KeyCode::ArrowRight),
        winit::event::ElementState::Pressed,
        false,
        ModifiersState::empty(),
    );

    assert_eq!(handler.inputs, vec![StarstrataInput::Right]);
    assert!(handler.pressed_movement_keys.is_empty());
}

#[test]
fn on_key_menu_open_key_d_pushes_right() {
    let mut handler = WinitInputHandler {
        menu_open: true,
        ..Default::default()
    };

    handler.on_key_inner(
        winit::keyboard::PhysicalKey::Code(KeyCode::KeyD),
        winit::event::ElementState::Pressed,
        false,
        ModifiersState::empty(),
    );

    assert_eq!(handler.inputs, vec![StarstrataInput::Right]);
    assert!(handler.pressed_movement_keys.is_empty());
}

fn press(handler: &mut WinitInputHandler, code: KeyCode, repeat: bool, mods: ModifiersState) {
    handler.on_key_inner(
        winit::keyboard::PhysicalKey::Code(code),
        winit::event::ElementState::Pressed,
        repeat,
        mods,
    );
}

#[test]
fn on_key_menu_closed_arrow_turns_once_per_press() {
    let mut handler = WinitInputHandler {
        menu_open: false,
        ..Default::default()
    };
    press(
        &mut handler,
        KeyCode::ArrowDown,
        false,
        ModifiersState::empty(),
    );
    press(
        &mut handler,
        KeyCode::ArrowDown,
        true,
        ModifiersState::empty(),
    );
    assert_eq!(
        handler.inputs,
        vec![StarstrataInput::FaceDown],
        "repeats ignored"
    );
    assert!(
        !handler.pressed_movement_keys.contains(&KeyCode::ArrowDown),
        "an arrow is not a held movement key"
    );
    assert!(
        handler.take_held_movement().is_empty(),
        "a turn never moves"
    );
}

#[test]
fn on_key_menu_closed_wasd_tracks_as_held_movement() {
    let mut handler = WinitInputHandler {
        menu_open: false,
        ..Default::default()
    };
    press(&mut handler, KeyCode::KeyS, false, ModifiersState::empty());
    assert!(handler.inputs.is_empty());
    assert!(handler.pressed_movement_keys.contains(&KeyCode::KeyS));
    assert_eq!(handler.take_held_movement(), vec![StarstrataInput::Down]);
}

#[test]
fn a_press_let_go_before_the_next_update_is_still_a_tap() {
    let mut handler = WinitInputHandler::default();
    press(&mut handler, KeyCode::KeyD, false, ModifiersState::empty());
    handler.on_key_inner(
        winit::keyboard::PhysicalKey::Code(KeyCode::KeyD),
        winit::event::ElementState::Released,
        false,
        ModifiersState::empty(),
    );
    assert!(handler.take_held_movement().is_empty());
    assert_eq!(handler.take_walk_tap(), Some(StarstrataInput::Right));
    assert_eq!(handler.take_walk_tap(), None, "once per press");
}

#[test]
fn key_repeats_and_pans_are_no_taps() {
    let mut handler = WinitInputHandler::default();
    press(&mut handler, KeyCode::KeyD, true, ModifiersState::empty());
    press(&mut handler, KeyCode::KeyD, false, ModifiersState::SHIFT);
    assert_eq!(handler.take_walk_tap(), None);
}

#[test]
fn on_key_menu_closed_shift_arrow_pans() {
    let mut handler = WinitInputHandler {
        menu_open: false,
        ..Default::default()
    };
    handler.modifiers = ModifiersState::SHIFT;
    press(
        &mut handler,
        KeyCode::ArrowLeft,
        false,
        ModifiersState::SHIFT,
    );
    assert!(handler.inputs.is_empty());
    assert_eq!(handler.take_held_movement(), vec![StarstrataInput::PanLeft]);
    // Letting go of Shift while still holding the arrow doesn't move.
    handler.modifiers = ModifiersState::empty();
    assert!(handler.take_held_movement().is_empty());
}

#[test]
fn map_key_arrows_face_and_wasd_move() {
    let none = ModifiersState::empty();
    let code = |c| winit::keyboard::PhysicalKey::Code(c);
    assert_eq!(
        map_key(code(KeyCode::ArrowUp), none),
        Some(StarstrataInput::FaceUp)
    );
    assert_eq!(
        map_key(code(KeyCode::ArrowRight), none),
        Some(StarstrataInput::FaceRight)
    );
    assert_eq!(
        map_key(code(KeyCode::KeyW), none),
        Some(StarstrataInput::Up)
    );
    assert_eq!(
        map_key(code(KeyCode::ArrowUp), ModifiersState::SHIFT),
        Some(StarstrataInput::PanUp)
    );
}

#[test]
fn release_while_menu_open_unsticks_key() {
    // 1. With menu closed, press W
    let mut handler = WinitInputHandler {
        menu_open: false,
        ..Default::default()
    };
    handler.on_key_inner(
        winit::keyboard::PhysicalKey::Code(KeyCode::KeyW),
        winit::event::ElementState::Pressed,
        false,
        ModifiersState::empty(),
    );
    assert!(handler.pressed_movement_keys.contains(&KeyCode::KeyW));

    // 2. Open menu, then release W
    handler.menu_open = true;
    handler.on_key_inner(
        winit::keyboard::PhysicalKey::Code(KeyCode::KeyW),
        winit::event::ElementState::Released,
        false,
        ModifiersState::empty(),
    );

    // 3. pressed_movement_keys should be empty
    assert!(handler.pressed_movement_keys.is_empty());
}

#[test]
fn shift_arrow_down_with_menu_open_pushes_down_not_pandown() {
    let mut handler = WinitInputHandler {
        menu_open: true,
        ..Default::default()
    };

    // Create ModifiersState with SHIFT set
    let mods = ModifiersState::SHIFT;

    handler.on_key_inner(
        winit::keyboard::PhysicalKey::Code(KeyCode::ArrowDown),
        winit::event::ElementState::Pressed,
        false,
        mods,
    );

    // Should push Down, not PanDown, while menu is open
    assert_eq!(handler.inputs, vec![StarstrataInput::Down]);
    assert!(handler.pressed_movement_keys.is_empty());
}

#[test]
fn held_keys_point_along_the_screen_and_opposites_cancel() {
    let mut handler = WinitInputHandler::default();
    assert_eq!(handler.held_direction(), (0, 0));
    handler
        .held_keys
        .extend([KeyCode::KeyW, KeyCode::ArrowRight]);
    assert_eq!(handler.held_direction(), (1, -1));
    handler.held_keys.insert(KeyCode::KeyA);
    assert_eq!(handler.held_direction(), (0, -1));
}

#[test]
fn the_cursor_drags_only_with_the_middle_button_down() {
    let mut handler = WinitInputHandler {
        cursor: Some((10.0, 10.0)),
        ..Default::default()
    };
    handler.drag_to((15.0, 10.0));
    assert_eq!(handler.dragged, (0.0, 0.0));
    handler.middle_down = true;
    handler.drag_to((15.0, 7.0));
    assert_eq!(handler.dragged, (5.0, -3.0));
}
