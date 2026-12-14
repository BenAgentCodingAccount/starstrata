//! Input while a screen is open: it goes to the topmost screen
//! ([`super::screens`]), a click as the framebuffer pixel it landed on.

use starstrata::game::GameEngine;
use starstrata::render::{RenderBackend, StarstrataInput};

use super::glue::window_to_fb;
use super::screens::{handle_top, Cx};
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
    handle_top(
        input,
        click,
        &mut Cx {
            engine,
            backend,
            handler,
            ui,
        },
    )
}
