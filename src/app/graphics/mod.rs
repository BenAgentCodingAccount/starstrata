//! The graphics game: a winit application ([`window_app::GraphicsApp`])
//! that winit runs; each step it takes lives in its own module.

mod activity_panel;
mod build_mode;
mod build_palette;
mod camera_mode;
mod click;
mod clock;
mod death_input;
mod debug_menu;
mod escape_input;
mod frame;
mod game_input;
mod glue;
mod held;
mod helm_panel;
mod inventory_panel;
mod menu_input;
mod menu_mouse;
mod panels;
#[cfg(test)]
mod pictures;
mod possession;
mod resource_panel;
mod rts_bar;
mod screens;
mod selection;
mod shortcuts;
mod skills_panel;
mod state;
mod system_map;
mod tick_cache;
mod time_control;
mod top_hud;
mod ui_scale;
mod walk;
mod window_app;
mod zoom;

use std::io;
use std::sync::Arc;
use std::time::{Duration, Instant};

use starstrata::game::GameEngine;
use starstrata::launcher::options::Options;
use starstrata::render::graphics::camera::Camera;
use starstrata::render::ui::ViewSettings;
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
    glue::start_camera(&mut backend, &engine);

    let tick_rate = options.tick_rate.max(1);
    let tick_duration = Duration::from_secs_f64(1.0 / tick_rate as f64);
    let windows_scale = window.scale_factor() as f32;
    let mut app = GraphicsApp {
        engine,
        backend,
        handler,
        window,
        ui: UiState {
            options_path,
            settings: ViewSettings {
                start_zoom: options.start_zoom,
                menu_size: options.menu_size,
            },
            windows_scale,
            resources: resource_panel::ResourcePanel {
                prefs: options.resources,
                ..Default::default()
            },
            ..UiState::default()
        },
        viewport: Viewport::new(options.resolution.0 as u32, options.resolution.1 as u32),
        tick_duration,
        clock: TickClock::new(tick_duration),
        last_update: Instant::now(),
        stale: true,
        acted: false,
        error: None,
    };
    event_loop
        .run_app(&mut app)
        .map_err(|e| io::Error::other(format!("window event loop failed: {e}")))?;
    app.error.map_or(Ok(()), Err)
}

/// Send this frame's queued inputs to the open screen, or to the game when
/// none is open. With no screen open, F1 and clicks on the debug menu are
/// the menu's, clicks on the speed buttons are theirs, clicks on the skills panel or its tab are the panel's, clicks
/// on the free camera's bar are the bar's, clicks on the
/// inventory tab or panel are the panel's, and so are keys while its popup
/// is open; clicks on the resource readout or its menu (under the
/// inventory) are the readout's. Returns `true` to quit.
fn route_inputs(
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    handler: &mut WinitInputHandler,
    ui: &mut UiState,
) -> bool {
    use starstrata::render::ui::{route_input, Route};
    let mut quit = false;
    let mut were_open = panels::open(ui);
    for input in std::mem::take(&mut handler.inputs) {
        panels::make_room(were_open, engine, backend, ui);
        were_open = panels::open(ui);
        if !ui.screens.any_open()
            && (activity_panel::key(input, ui)
                || debug_menu::click(input, engine, backend, handler, ui)
                || top_hud::click(input, backend, handler, &mut ui.time)
                || skills_panel::click(input, engine, backend, handler, ui)
                || rts_bar::click(input, engine, backend, handler, ui)
                || helm_panel::press(input, engine, backend, handler, ui)
                || to_inventory(input, engine, backend, handler, ui)
                || resource_panel::click(input, engine, backend, handler, ui)
                || activity_panel::click(input, engine, backend, handler, ui))
        {
            continue;
        }
        match route_input(ui.screens.any_open(), input) {
            Route::Menu => {
                quit |= menu_input::handle_menu_input(input, engine, backend, handler, ui);
            }
            Route::Game => {
                game_input::handle_game_input(input, engine, backend, handler, ui);
            }
        }
    }
    panels::make_room(were_open, engine, backend, ui);
    quit
}

/// Give `input` to the inventory panel if it is the panel's; `true` when
/// it took it.
fn to_inventory(
    input: starstrata::render::StarstrataInput,
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    handler: &mut WinitInputHandler,
    ui: &mut UiState,
) -> bool {
    use starstrata::render::StarstrataInput as I;
    // With nobody possessed there is no inventory and no health doll.
    if engine.player().is_none() {
        return false;
    }
    match input {
        I::MouseLeft { x, y } | I::MouseRight { x, y } => {
            let fb = glue::window_to_fb(handler, backend, x, y);
            if matches!(input, I::MouseLeft { .. }) && pick_target(fb, backend, ui) {
                return true;
            }
            inventory_panel::click(input, fb, engine, backend, handler, ui)
        }
        // Pausing works with the inventory open.
        _ if ui.inventory.popup_open() && input != I::TogglePause => {
            inventory_panel::key(input, engine, backend, handler, ui);
            true
        }
        _ => false,
    }
}

/// A left click on a part of the health doll at framebuffer `fb` makes it
/// the target zone; `true` when it did.
fn pick_target(fb: (f32, f32), backend: &RenderBackend, ui: &mut UiState) -> bool {
    let win = (backend.width(), backend.height());
    let at = (fb.0 as i32, fb.1 as i32);
    match starstrata::render::health_hud::part_at(win, at) {
        Some(part) => {
            ui.target = part;
            true
        }
        None => false,
    }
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
