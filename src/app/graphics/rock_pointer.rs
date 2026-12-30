//! The rock the mouse points at from the helm of a ship in mining mode: it
//! is outlined and told of, and a click marks it to be mined.

use starstrata::game::world::Position;
use starstrata::game::{GameEngine, TRANSFORM_UNITS_PER_TILE as TILE};
use starstrata::render::RenderBackend;

use super::glue::{camera, window_to_fb};
use super::layers;
use super::state::UiState;
use crate::app::winit_input::WinitInputHandler;

/// The rock under framebuffer pixel `(fx, fy)`, in mining mode.
pub(super) fn under(
    engine: &GameEngine,
    backend: &mut RenderBackend,
    (fx, fy): (f32, f32),
) -> Option<Position> {
    if engine.mining_switch() != Some(true) {
        return None;
    }
    let (x, y) = camera(backend)?.screen_to_world(fx, fy);
    let units = |v: f32| (f64::from(v) * TILE as f64) as i64;
    engine.rock_at((units(x), units(y)))
}

/// The rock under the mouse, while nothing of the display is.
pub(super) fn pointed(
    engine: &GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &UiState,
) -> Option<Position> {
    let (x, y) = handler.cursor.filter(|_| !ui.screens.any_open())?;
    let fb = window_to_fb(handler, backend, x as i32, y as i32);
    if ui.inventory.popup_open() || layers::at(fb, engine, backend, ui).is_some() {
        return None;
    }
    under(engine, backend, fb)
}
