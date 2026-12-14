//! The mouse over open menus: the top screen's selection follows the
//! pointer (hover). Clicks go through the screens' own input
//! ([`super::screens::as_key`]).

use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::RenderBackend;

use super::glue::window_to_fb;
use super::screens::hit;
use super::state::UiState;
use crate::app::winit_input::WinitInputHandler;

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
    screen.point((fx, fy), engine, backend);
    if let MenuHit::Row(row) = hit(screen, fx, fy, engine, backend) {
        if let Some(selected) = screen.selected() {
            *selected = row;
        }
    }
}
