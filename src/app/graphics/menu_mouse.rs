//! The mouse over open menus: the top screen's selection follows the
//! pointer (hover), and one that zooms gets the wheel. Clicks go through the screens' own input
//! ([`super::screens::as_key`]).

use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::RenderBackend;

use super::glue::window_to_fb;
use super::state::UiState;
use crate::app::winit_input::WinitInputHandler;

/// The wheel's notches since the last look, for a top screen that takes them.
pub(super) fn wheel(
    engine: &GameEngine,
    backend: &mut RenderBackend,
    handler: &mut WinitInputHandler,
    ui: &mut UiState,
) {
    let (Some((x, y)), Some(screen)) = (handler.cursor, ui.screens.top_mut()) else {
        return;
    };
    let notches = handler.wheel;
    if notches == 0 || !screen.takes_wheel() {
        return;
    }
    handler.wheel = 0;
    let at = window_to_fb(handler, backend, x as i32, y as i32);
    screen.wheel(notches, at, engine, backend);
}

/// While a menu is open, select the row under the pointer when it moved.
pub(super) fn hover(
    engine: &GameEngine,
    backend: &mut RenderBackend,
    handler: &mut WinitInputHandler,
    ui: &mut UiState,
) {
    if !std::mem::take(&mut handler.cursor_moved) {
        return;
    }
    let (Some((x, y)), Some(screen)) = (handler.cursor, ui.screens.top_mut()) else {
        return;
    };
    let (fx, fy) = window_to_fb(handler, backend, x as i32, y as i32);
    if handler.left_down || handler.middle_down {
        screen.drag((fx, fy), engine, backend);
    } else {
        screen.point((fx, fy), engine, backend);
    }
    if let MenuHit::Row(row) = screen.hit((fx, fy), engine, backend) {
        if let Some(selected) = screen.selected() {
            *selected = row;
        }
    }
}
