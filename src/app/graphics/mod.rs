//! The graphics game: a winit application ([`window_app::GraphicsApp`])
//! that winit runs; each step it takes lives in its own module.

mod click;
mod clock;
mod escape_input;
mod frame;
mod game_input;
mod glue;
mod held;
mod menu_input;
mod menu_mouse;
mod state;
mod window_app;

use std::io;
use std::sync::Arc;
use std::time::{Duration, Instant};

use starstrata::game::GameEngine;
use starstrata::launcher::options::Options;
use starstrata::render::graphics::camera::Camera;
use starstrata::render::{RenderBackend, Viewport};

use super::winit_input::WinitInputHandler;
use clock::TickClock;
use state::UiState;
use window_app::GraphicsApp;

/// Run the game in `window` until it closes or the player quits. Raw
/// terminal mode is never entered here.
pub(crate) fn run_graphics_loop(
    options: Options,
    options_path: std::path::PathBuf,
    mut backend: RenderBackend,
    event_loop: winit::event_loop::EventLoop<()>,
    handler: Box<WinitInputHandler>,
    window: Arc<winit::window::Window>,
    mut engine: GameEngine,
) -> io::Result<()> {
    glue::load_graphics_assets(&mut backend, engine.defs());
    engine.set_debug(options.debug);
    // The camera starts on the player, not on the world origin.
    glue::follow_player(&mut backend, &engine);

    let tick_rate = options.tick_rate.max(1);
    let tick_duration = Duration::from_secs_f64(1.0 / tick_rate as f64);
    let mut app = GraphicsApp {
        engine,
        backend,
        handler,
        window,
        ui: UiState {
            options_path,
            start_tiles: options.start_tiles_each_way,
            ..UiState::default()
        },
        viewport: Viewport::new(options.resolution.0 as u32, options.resolution.1 as u32),
        tick_duration,
        clock: TickClock::new(tick_duration),
        last_update: Instant::now(),
        stale: true,
        error: None,
    };
    event_loop
        .run_app(&mut app)
        .map_err(|e| io::Error::other(format!("window event loop failed: {e}")))?;
    app.error.map_or(Ok(()), Err)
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
            Route::Menu => {
                quit |= menu_input::handle_menu_input(input, engine, backend, handler, ui);
            }
            Route::Game => {
                game_input::handle_game_input(input, engine, backend, handler, ui);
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
