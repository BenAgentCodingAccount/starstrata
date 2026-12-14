//! The escape menu in the window: opening it (Esc with nothing else open),
//! its input, and acting on what it returns: settings, saving and loading.
//! While it is open the game is paused (`window_app.rs` runs no ticks).

use starstrata::game::GameEngine;
use starstrata::launcher::named_saves::{list_saves, named_save_path, saves_dir};
use starstrata::launcher::options::Options;
use starstrata::launcher::save_system::{load_game, save_game};
use starstrata::render::graphics::camera::Camera;
use starstrata::render::ui::{EscapeEffect, EscapeMenu};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::glue::{follow_player, load_graphics_assets, zoom_with};
use super::menu_mouse::click_as_key;
use super::state::{Screens, UiState};
use crate::app::winit_input::{help_lines, WinitInputHandler};

/// Open the escape menu (pausing the game): its controls page built from
/// the key bindings, its load page from the saves on disk.
pub(super) fn open(handler: &mut WinitInputHandler, ui: &mut UiState) {
    handler.release_held_movement();
    let saves = list_saves(&saves_dir()).unwrap_or_else(|e| {
        ui.say(format!("Could not list saves: {e}"));
        Vec::new()
    });
    ui.screens.escape = Some(EscapeMenu::open(
        ui.start_tiles,
        help_lines(),
        saves,
        ui.save_name.clone(),
    ));
}

/// Send `input` (a click at framebuffer `click`, if one) to the open
/// escape menu. Returns `true` to quit.
pub(super) fn handle(
    input: StarstrataInput,
    click: Option<(f32, f32)>,
    engine: &mut GameEngine,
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
        EscapeEffect::Save { name, then_quit } => return save(&name, then_quit, engine, ui),
        EscapeEffect::Load(name) => load(&name, engine, backend, ui),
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

/// Save the game as `name` and resume, or quit when `then_quit`. A failed
/// save says why and stays on the save page. Returns `true` to quit.
fn save(name: &str, then_quit: bool, engine: &GameEngine, ui: &mut UiState) -> bool {
    match save_game(engine, &named_save_path(&saves_dir(), name)) {
        Ok(()) => {
            ui.save_name = name.to_string();
            ui.screens.escape = None;
            ui.say(format!("Saved \"{name}\""));
            then_quit
        }
        Err(e) => {
            ui.say(format!("Could not save: {e}"));
            false
        }
    }
}

/// Load the save named `name` in place of the game being played, and
/// resume it with every screen closed. A failed load says why and leaves
/// the game as it was.
fn load(name: &str, engine: &mut GameEngine, backend: &mut RenderBackend, ui: &mut UiState) {
    let mut loaded = match load_game(&named_save_path(&saves_dir(), name)) {
        Ok(loaded) => loaded,
        Err(e) => {
            ui.say(format!("Could not load \"{name}\": {e}"));
            return;
        }
    };
    loaded.set_debug(engine.debug());
    *engine = loaded;
    load_graphics_assets(backend, engine.defs());
    follow_player(backend, engine);
    ui.screens = Screens::default();
    ui.hover = None;
    ui.helm_sent = None;
    ui.reorient.clear();
    ui.save_name = name.to_string();
    ui.say(format!("Loaded \"{name}\""));
}
