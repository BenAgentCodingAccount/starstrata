//! Input while a screen is open: the right-click menu, the look window, and
//! the keyboard menus (pick-up, inventory, build, helm).

use starstrata::game::GameEngine;
use starstrata::render::mouse::MenuEffect;
use starstrata::render::snapshot::inventory_rows;
use starstrata::render::ui::{BuildEffect, PickUpEffect, ScreenEffect};
use starstrata::render::{RenderBackend, StarstrataInput};

use starstrata::render::graphics::ui_draw::MenuHit;

use super::click::apply_click;
use super::glue::{fit_on_screen, menu_hit, player_at, window_to_fb};
use super::menu_mouse::click_as_key;
use super::state::UiState;
use crate::app::winit_input::WinitInputHandler;

/// Send `input` to the topmost open screen. Returns `true` to quit (Exit
/// in the escape menu).
pub(super) fn handle_menu_input(
    input: StarstrataInput,
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    handler: &mut WinitInputHandler,
    ui: &mut UiState,
) -> bool {
    let click = match input {
        StarstrataInput::MouseLeft { x, y } | StarstrataInput::MouseRight { x, y } => {
            Some(window_to_fb(handler, backend, x, y))
        }
        _ => None,
    };
    // The escape menu opens alone; the right-click menu and the look
    // window sit on top of the rest.
    if ui.screens.escape.is_some() {
        return super::escape_input::handle(input, click, engine, backend, ui);
    }
    if ui.screens.context.is_some() {
        context_menu_input(input, click, engine, backend, ui);
        return false;
    }
    if let Some(screen) = &mut ui.screens.look {
        if click.is_some() || screen.handle(input) == MenuEffect::Close {
            ui.screens.look = None;
        }
        return false;
    }
    let input = match click {
        Some((fx, fy)) => match click_as_key(fx, fy, engine, backend, ui) {
            Some(input) => input,
            None => return false,
        },
        None => input,
    };
    keyboard_menu_input(input, engine, handler, ui);
    false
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
                MenuHit::Outside | MenuHit::Close => MenuEffect::Close,
                MenuHit::Panel => MenuEffect::None,
                MenuHit::Row(row) => menu.click(Some(row)),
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

/// A key (or a click turned into a key) on the open keyboard menu.
fn keyboard_menu_input(
    input: StarstrataInput,
    engine: &mut GameEngine,
    handler: &mut WinitInputHandler,
    ui: &mut UiState,
) {
    let screens = &mut ui.screens;
    if let Some(screen) = &mut screens.pickup {
        match screen.handle(input, &engine.ground_items()) {
            PickUpEffect::None => {}
            PickUpEffect::Close => {
                handler.release_held_movement();
                screens.pickup = None;
            }
            PickUpEffect::Enqueue(cmd) => engine.enqueue(cmd),
            PickUpEffect::Message(text) => ui.say(text),
        }
    } else if let Some(screen) = &mut screens.inventory {
        match screen.handle(input, &inventory_rows(engine)) {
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
