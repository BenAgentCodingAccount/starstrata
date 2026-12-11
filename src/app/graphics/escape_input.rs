//! The escape menu in the window: opening it (Esc with nothing else open),
//! its input, and acting on what it returns. While it is open the game is
//! paused (`window_app.rs` runs no ticks).

use starstrata::game::GameEngine;
use starstrata::launcher::options::Options;
use starstrata::render::graphics::camera::Camera;
use starstrata::render::ui::{EscapeEffect, EscapeMenu};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::glue::zoom_with;
use super::menu_mouse::click_as_key;
use super::state::UiState;
use crate::app::winit_input::{help_lines, WinitInputHandler};

/// Open the escape menu (pausing the game), its controls page built from
/// the key bindings.
pub(super) fn open(handler: &mut WinitInputHandler, ui: &mut UiState) {
    handler.release_held_movement();
    ui.screens.escape = Some(EscapeMenu::open(ui.start_tiles, help_lines()));
}

/// Send `input` (a click at framebuffer `click`, if one) to the open
/// escape menu. Returns `true` to quit.
pub(super) fn handle(
    input: StarstrataInput,
    click: Option<(f32, f32)>,
    engine: &GameEngine,
    backend: &mut RenderBackend,
    ui: &mut UiState,
) -> bool {
    let input = match click {
        Some((fx, fy)) => match click_as_key(fx, fy, engine, backend, ui) {
            Some(input) => input,
            None => return false,
        },
        None => input,
    };
    let Some(menu) = &mut ui.screens.escape else {
        return false;
    };
    match menu.handle(input) {
        EscapeEffect::None => {}
        EscapeEffect::Resume => ui.screens.escape = None,
        EscapeEffect::Quit => return true,
        EscapeEffect::StartTiles(tiles) => set_start_tiles(tiles, backend, ui),
    }
    false
}

/// Keep the start zoom in the options file and show it now.
fn set_start_tiles(tiles: u32, backend: &mut RenderBackend, ui: &mut UiState) {
    ui.start_tiles = tiles;
    let (w, h) = (backend.width(), backend.height());
    zoom_with(backend, |_| Camera::start_zoom(w, h, tiles));
    if let Err(e) = Options::save_start_tiles(&ui.options_path, tiles) {
        ui.say(format!("Could not save settings: {e}"));
    }
}
