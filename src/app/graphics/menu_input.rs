//! Input while a screen is open: the right-click menu, the look window, and
//! the keyboard menus (pick-up, inventory, build, helm).

use starstrata::game::GameEngine;
use starstrata::render::mouse::MenuEffect;
use starstrata::render::ui::{BuildEffect, PickUpEffect, ScreenEffect, UiElement};
use starstrata::render::{build_snapshot, RenderBackend, StarstrataInput};

use super::click::apply_click;
use super::glue::{fit_on_screen, menu_hit, player_at, window_to_fb};
use super::state::UiState;
use crate::app::winit_input::WinitInputHandler;

/// Send `input` to the topmost open screen.
pub(super) fn handle_menu_input(
    input: StarstrataInput,
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    handler: &mut WinitInputHandler,
    ui: &mut UiState,
) {
    let click = match input {
        StarstrataInput::MouseLeft { x, y } | StarstrataInput::MouseRight { x, y } => {
            Some(window_to_fb(handler, backend, x, y))
        }
        _ => None,
    };
    // The right-click menu and the look window sit on top.
    if ui.screens.context.is_some() {
        context_menu_input(input, click, engine, backend, ui);
        return;
    }
    if let Some(screen) = &mut ui.screens.look {
        if click.is_some() || screen.handle(input) == MenuEffect::Close {
            ui.screens.look = None;
        }
        return;
    }
    let input = match click {
        Some((fx, fy)) => match click_on_keyboard_menu(fx, fy, engine, backend, ui) {
            Some(input) => input,
            None => return,
        },
        None => input,
    };
    keyboard_menu_input(input, engine, handler, ui);
}

/// Input to the right-click menu: a click on a row picks it, a click
/// outside closes it.
fn context_menu_input(
    input: StarstrataInput,
    click: Option<(f32, f32)>,
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    ui: &mut UiState,
) {
    let Some(menu) = &mut ui.screens.context else {
        return;
    };
    let effect = match click {
        Some((fx, fy)) => {
            let element = fit_on_screen(backend, menu.element());
            match menu_hit(backend, &element, fx, fy) {
                None => MenuEffect::Close,
                Some(None) => MenuEffect::None,
                Some(row) => menu.click(row),
            }
        }
        None => menu.handle(input),
    };
    match effect {
        MenuEffect::None => {}
        MenuEffect::Close => ui.screens.context = None,
        MenuEffect::Choose(choice) => {
            let look = menu.look.clone();
            ui.screens.context = None;
            if let Some(player) = player_at(engine) {
                let effect = starstrata::render::mouse::apply_choice(&choice, &look, player);
                apply_click(effect, engine, (look.x, look.y), ui);
            }
        }
    }
}

/// A click on a keyboard menu, as the key it stands for: on a row it
/// selects the row and confirms (Enter), outside the menu it closes it
/// (Esc). `None` when the click does nothing (on the title).
fn click_on_keyboard_menu(
    fx: f32,
    fy: f32,
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    ui: &mut UiState,
) -> Option<StarstrataInput> {
    let (win_w, win_h) = (backend.width(), backend.height());
    let snapshot = build_snapshot(engine);
    let screens = &mut ui.screens;
    let elements = if let Some(screen) = &screens.pickup {
        screen.elements(&snapshot.ground_items, win_w, win_h)
    } else if let Some(screen) = &screens.inventory {
        screen.elements(&snapshot.inventory, win_w, win_h)
    } else if let Some(screen) = &screens.build {
        screen.elements(win_w, win_h)
    } else if let Some(screen) = &screens.helm {
        screen.elements(win_w, win_h)
    } else {
        Vec::new()
    };
    // The topmost menu element (a prompt draws last).
    let hit = elements
        .iter()
        .rev()
        .find(|e| matches!(e, UiElement::Menu { .. }))
        .map(|e| menu_hit(backend, e, fx, fy));
    let menu = if let Some(screen) = &mut screens.pickup {
        screen.prompt.is_none().then_some(&mut screen.menu)
    } else if let Some(screen) = &mut screens.inventory {
        screen.prompt.is_none().then_some(&mut screen.menu)
    } else if let Some(screen) = &mut screens.build {
        Some(&mut screen.menu)
    } else {
        screens.helm.as_mut().map(|screen| &mut screen.menu)
    };
    match hit {
        Some(None) | None => Some(StarstrataInput::Quit),
        Some(Some(None)) => None,
        Some(Some(Some(row))) => {
            if let Some(menu) = menu {
                menu.selected = row;
            }
            Some(StarstrataInput::Confirm)
        }
    }
}

/// A key (or a click turned into a key) on the open keyboard menu.
fn keyboard_menu_input(
    input: StarstrataInput,
    engine: &mut GameEngine,
    handler: &mut WinitInputHandler,
    ui: &mut UiState,
) {
    let screens = &mut ui.screens;
    if let Some(screen) = &mut screens.pickup {
        let snapshot = build_snapshot(engine);
        match screen.handle(input, &snapshot.ground_items) {
            PickUpEffect::None => {}
            PickUpEffect::Close => {
                handler.release_held_movement();
                screens.pickup = None;
            }
            PickUpEffect::Enqueue(cmd) => engine.enqueue(cmd),
            PickUpEffect::Message(text) => ui.say(text),
        }
    } else if let Some(screen) = &mut screens.inventory {
        let snapshot = build_snapshot(engine);
        match screen.handle(input, &snapshot.inventory) {
            ScreenEffect::None => {}
            ScreenEffect::Close => {
                handler.release_held_movement();
                screens.inventory = None;
            }
            // The screen stays open after a drop; its selection is clamped
            // to the shrunk inventory on the next input.
            ScreenEffect::Enqueue(cmd) => engine.enqueue(cmd),
        }
    } else if let Some(screen) = &mut screens.build {
        match screen.handle(input) {
            BuildEffect::None => {}
            BuildEffect::Close => {
                handler.release_held_movement();
                screens.build = None;
            }
            BuildEffect::Enqueue(cmd) => {
                engine.enqueue(cmd);
                handler.release_held_movement();
                screens.build = None;
                if let Some(hint) = starstrata::render::ui::build_hint(&cmd) {
                    ui.say(hint);
                }
            }
            BuildEffect::Message(text) => ui.say(text),
        }
    } else if let Some(screen) = &mut screens.helm {
        match screen.handle(input) {
            BuildEffect::None => {}
            BuildEffect::Close => screens.helm = None,
            BuildEffect::Enqueue(cmd) => {
                engine.enqueue(cmd);
                screens.helm = None;
            }
            BuildEffect::Message(text) => ui.say(text),
        }
    }
}
