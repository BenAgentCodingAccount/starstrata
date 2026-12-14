//! Keys acted on every frame while held: the helm controls, walking,
//! camera pan and zoom.

use std::time::Duration;

use starstrata::game::world::PlayerCommand;
use starstrata::game::GameEngine;
use starstrata::render::graphics::camera::Camera;
use starstrata::render::{held_move_to_enqueue, RenderBackend, StarstrataInput};

use super::game_input::PAN_STEP;
use super::glue::{pan, zoom_with};
use super::state::UiState;
use crate::app::winit_input::WinitInputHandler;

/// Act on every held key for this frame.
pub(super) fn apply_held_keys(
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    handler: &mut WinitInputHandler,
    ui: &mut UiState,
    tick_duration: Duration,
) {
    send_helm_controls(engine, handler, ui);
    if !ui.screens.blocks_held_movement() {
        held_movement(engine, backend, handler);
    }
    if !ui.screens.blocks_held_zoom() {
        held_zoom(backend, handler, tick_duration);
    }
}

/// At a helm, the held keys are the helm controls: send them when they
/// change. A screen open on top lets go of every control. Off the helm,
/// forget the helm state and close its menu.
fn send_helm_controls(engine: &mut GameEngine, handler: &WinitInputHandler, ui: &mut UiState) {
    let Some(engine_controls) = engine.piloting().map(|p| (p.forward, p.strafe, p.turn)) else {
        // The helm screen closes itself (`Screen::stale`).
        ui.helm_sent = None;
        return;
    };
    let want = if ui.screens.any_open() {
        (0, 0, 0)
    } else {
        starstrata::render::ui::helm_controls(&handler.helm_keys(), handler.modifiers.shift_key())
    };
    if ui.helm_sent.unwrap_or(engine_controls) != want {
        let (forward, strafe, turn) = want;
        engine.enqueue(PlayerCommand::Helm {
            forward,
            strafe,
            turn,
        });
        ui.helm_sent = Some(want);
    }
}

/// Held WASD walks (at most one queued step, so no backlog builds up);
/// held Shift+direction pans the camera. Nothing walks at a helm.
fn held_movement(
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    handler: &mut WinitInputHandler,
) {
    use StarstrataInput as I;
    let piloting = engine.piloting().is_some();
    for input in handler.take_held_movement() {
        match input {
            I::Up | I::Down | I::Left | I::Right if piloting => {}
            I::Up | I::Down | I::Left | I::Right => {
                if let Some(intent) = held_move_to_enqueue(engine.queued_intents(), Some(input)) {
                    engine.enqueue_tree_move(intent);
                }
            }
            I::PanUp => pan(backend, 0.0, -PAN_STEP),
            I::PanDown => pan(backend, 0.0, PAN_STEP),
            I::PanLeft => pan(backend, -PAN_STEP, 0.0),
            I::PanRight => pan(backend, PAN_STEP, 0.0),
            _ => {}
        }
    }
}

/// Held `=`/`-` zooms at a steady rate per tick.
fn held_zoom(backend: &mut RenderBackend, handler: &mut WinitInputHandler, tick: Duration) {
    let dt = tick.as_secs_f32();
    for input in handler.take_held_zoom() {
        let dir = match input {
            StarstrataInput::ZoomIn => 1,
            StarstrataInput::ZoomOut => -1,
            _ => continue,
        };
        zoom_with(backend, |z| Camera::zoom_step(z, dir, dt));
    }
}
