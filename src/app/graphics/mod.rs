//! The graphics game loop: pump window events, route input, tick at a fixed
//! rate, and draw a frame. Each step lives in its own module.

mod click;
mod clock;
mod frame;
mod game_input;
mod glue;
mod held;
mod menu_input;
mod state;

use std::io;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use starstrata::game::GameEngine;
use starstrata::launcher::options::Options;
use starstrata::render::graphics::camera::Camera;
use starstrata::render::{RenderBackend, Viewport};
use winit::platform::pump_events::{EventLoopExtPumpEvents, PumpStatus};

use super::winit_input::WinitInputHandler;
use super::SHUTDOWN;
use clock::TickClock;
use state::UiState;

/// Run the game in the window until it closes or the player quits. Raw
/// terminal mode is never entered here.
pub(crate) fn run_graphics_loop(
    options: Options,
    debug: bool,
    mut backend: RenderBackend,
    mut event_loop: winit::event_loop::EventLoop<()>,
    handler: &mut WinitInputHandler,
    mut engine: GameEngine,
) -> io::Result<()> {
    glue::load_graphics_assets(&mut backend, engine.defs());
    engine.set_debug(debug);
    // The camera starts on the player, not on the world origin.
    glue::follow_player(&mut backend, &engine);

    let mut viewport = Viewport::new(options.resolution.0 as u32, options.resolution.1 as u32);
    let tick_rate = options.tick_rate.max(1);
    let tick_duration = Duration::from_secs_f64(1.0 / tick_rate as f64);
    let mut clock = TickClock::new(tick_duration);
    let mut last_frame = Instant::now();
    let mut ui = UiState::default();

    while !SHUTDOWN.load(Ordering::SeqCst) {
        handler.menu_open = ui.screens.any_open();
        // Wait for input until the next tick is due (no busy spin); while a
        // grid moves, wake every frame so it glides between ticks.
        let mut wait = clock.until_next(last_frame.elapsed());
        if engine.grids().iter().any(|g| g.moving()) {
            wait = wait.min(frame::FRAME_INTERVAL);
        }
        if let PumpStatus::Exit(_) = event_loop.pump_app_events(Some(wait), handler) {
            break;
        }

        let quit = route_inputs(&mut engine, &mut backend, handler, &mut ui);
        held::apply_held_keys(&mut engine, &mut backend, handler, &mut ui, tick_duration);
        if quit || handler.close {
            break;
        }
        apply_resize(&mut backend, handler, &mut viewport);

        // Fixed timestep: every whole tick of real time owed runs a tick
        // (a few at most after a stall), and what is left over carries on.
        let now = Instant::now();
        clock.add(now - last_frame);
        last_frame = now;
        while clock.take_tick() {
            engine.tick();
            if let Some(notice) = engine.take_notice() {
                ui.say(notice.to_string());
            }
            glue::follow_player(&mut backend, &engine);
        }
        close_empty_pickup(&mut engine, handler, &mut ui);

        let blend = clock.blend();
        let snapshot = frame::compose_frame(&mut engine, &mut backend, handler, &mut ui, blend);
        backend.draw(&snapshot)?;
    }
    Ok(())
}

/// Send this frame's queued inputs to the open screen, or to the game when
/// none is open. Returns `true` to quit.
fn route_inputs(
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    handler: &mut WinitInputHandler,
    ui: &mut UiState,
) -> bool {
    use starstrata::render::ui::{route_input, Route};
    let mut quit = false;
    for input in std::mem::take(&mut handler.inputs) {
        match route_input(ui.screens.any_open(), input) {
            Route::Menu => menu_input::handle_menu_input(input, engine, backend, handler, ui),
            Route::Game => {
                quit |= game_input::handle_game_input(input, engine, backend, handler, ui);
            }
        }
    }
    quit
}

/// Resize the framebuffer to a resized window (clamped to the framebuffer
/// limit). The zoom stays, so a bigger window shows more tiles.
fn apply_resize(
    backend: &mut RenderBackend,
    handler: &mut WinitInputHandler,
    viewport: &mut Viewport,
) {
    let Some((w, h)) = handler.resize.take() else {
        return;
    };
    if w == viewport.width() && h == viewport.height() {
        return;
    }
    viewport.set_size(w, h);
    let (fb_w, fb_h, _, _) = Camera::fit_framebuffer(w, h);
    if let Err(e) = backend.resize(fb_w, fb_h) {
        eprintln!("Warning: failed to resize backend: {e}");
    }
}

/// Close the pick-up screen once no items are left under the player. A
/// failed pick-up (a full inventory) leaves the items, so it stays open.
fn close_empty_pickup(engine: &mut GameEngine, handler: &mut WinitInputHandler, ui: &mut UiState) {
    if ui.screens.pickup.is_none() {
        return;
    }
    if !starstrata::render::ui::pick_up_screen_still_needed(&engine.ground_items()) {
        handler.release_held_movement();
        ui.screens.pickup = None;
    }
}
