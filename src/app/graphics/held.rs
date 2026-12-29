//! Keys and buttons acted on every frame while held: the helm controls,
//! walking, camera pan and zoom, and a cutter cutting.

use std::time::Duration;

use starstrata::game::world::PlayerCommand;
use starstrata::game::GameEngine;
use starstrata::render::graphics::camera::Camera;
use starstrata::render::mouse::{aim, ClickEffect};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::camera_mode::{self, CameraMode};
use super::glue::{camera, window_to_fb};
use super::state::UiState;
use super::time_control::SimSpeed;
use super::zoom;
use crate::app::winit_input::WinitInputHandler;

/// The longest step of held keys acted on at once: the loop may have slept
/// before the key went down.
const LONGEST_STEP: Duration = Duration::from_millis(50);

/// Act on every held key for the `elapsed` time since the last update.
/// Returns whether the camera is moving, so the next frame should come soon.
pub(super) fn apply_held_keys(
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    handler: &mut WinitInputHandler,
    ui: &mut UiState,
    elapsed: Duration,
) -> bool {
    let dt = elapsed.min(LONGEST_STEP).as_secs_f32();
    send_helm_controls(engine, handler, ui);
    steer_adrift(engine, handler, ui);
    cut_on(engine, backend, handler, ui);
    let dragged = std::mem::take(&mut handler.dragged);
    let mut moving = false;
    // A press nothing walks for is forgotten.
    let tapped = handler.take_walk_tap();
    if !ui.screens.blocks_held_movement() {
        match CameraMode::of(engine) {
            CameraMode::LockedFollow => held_movement(engine, handler, ui, tapped, elapsed),
            CameraMode::GodPan => {
                let panned = free_pan(backend, handler, dragged, dt);
                if panned || dragged != (0.0, 0.0) {
                    ui.pointer.view_moved();
                }
                moving |= panned;
            }
        }
    }
    if !ui.screens.blocks_held_zoom() {
        moving |= held_zoom(engine, backend, handler, ui, dt);
    }
    moving |= super::follow::keep_up(dt, engine, backend, ui);
    moving | zoom::settle(dt, engine, backend, ui)
}

/// Pan the free camera: with the held keys, and by `dragged` window pixels,
/// so what was under the cursor stays there. Returns whether the keys move
/// it (a drag comes with its own events).
fn free_pan(
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    dragged: (f64, f64),
    dt: f32,
) -> bool {
    let (dx, dy) = window_to_fb(handler, backend, dragged.0 as i32, dragged.1 as i32);
    let Some(cam) = camera(backend) else {
        return false;
    };
    cam.pan_screen(-dx / cam.zoom(), -dy / cam.zoom());
    camera_mode::steer(cam, handler.held_direction(), dt)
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

/// Adrift, the same keys steer with what drives them: a burn a tick while
/// any is held. None held, or a screen open, ends a turn under way.
fn steer_adrift(engine: &mut GameEngine, handler: &WinitInputHandler, ui: &UiState) {
    let Some(body) = engine.player_adrift().copied() else {
        return;
    };
    let (thrust, strafe, turn) = if ui.screens.any_open() || ui.speed() == SimSpeed::Paused {
        (0, 0, 0)
    } else {
        starstrata::render::ui::helm_controls(&handler.helm_keys(), handler.modifiers.shift_key())
    };
    let idle = (thrust, strafe, turn) == (0, 0, 0) && (body.ang_vel == 0 || !body.rcs_armed);
    if !idle && engine.queued_intents() == 0 {
        engine.enqueue(PlayerCommand::SteerDrift {
            thrust,
            strafe,
            turn,
        });
    }
}

/// With the button still down from a click with a cutter, it goes on cutting
/// at the cursor, each time it is ready.
fn cut_on(
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &mut UiState,
) {
    ui.cutting &= handler.left_down && !ui.screens.any_open();
    if !ui.cutting || ui.speed() == SimSpeed::Paused || engine.queued_intents() > 0 {
        return;
    }
    let held = engine.player().and_then(|p| engine.stance_of(p));
    let ready = held.filter(|h| h.cutter && h.ready && h.loaded);
    let (Some(held), Some((x, y))) = (ready, handler.cursor) else {
        return;
    };
    let (x, y) = window_to_fb(handler, backend, x as i32, y as i32);
    let Some(point) = camera(backend).map(|cam| cam.screen_to_world(x, y)) else {
        return;
    };
    if let ClickEffect::Enqueue { commands, .. } = aim::shoot(&held, point) {
        for command in commands {
            engine.enqueue(command);
        }
    }
}

/// WASD walks ([`super::walk`]). Nothing walks at a helm, or adrift.
fn held_movement(
    engine: &mut GameEngine,
    handler: &mut WinitInputHandler,
    ui: &mut UiState,
    tapped: Option<StarstrataInput>,
    elapsed: Duration,
) {
    if engine.piloting().is_some() || engine.player_adrift().is_some() {
        return;
    }
    let held = handler.take_held_movement().pop();
    let paused = ui.speed() == SimSpeed::Paused;
    ui.walk.update(engine, tapped, held, paused, elapsed);
}

/// Held `=`/`-` zooms at a steady rate. Returns whether one is held.
fn held_zoom(
    engine: &GameEngine,
    backend: &mut RenderBackend,
    handler: &mut WinitInputHandler,
    ui: &mut UiState,
    dt: f32,
) -> bool {
    let mut zooming = false;
    for input in handler.take_held_zoom() {
        let dir = match input {
            StarstrataInput::ZoomIn => 1,
            StarstrataInput::ZoomOut => -1,
            _ => continue,
        };
        zoom::by(Camera::zoom_step(1.0, dir, dt), None, engine, backend, ui);
        zooming = true;
    }
    zooming
}
