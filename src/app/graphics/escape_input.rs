//! The escape menu in the window: opening it (Esc with nothing else open),
//! its input as a [`Screen`], and acting on what it returns: settings,
//! saving and loading. While it is open the game is paused
//! ([`Screen::pauses_game`]: `window_app.rs` runs no ticks).

use starstrata::game::GameEngine;
use starstrata::launcher::named_saves::{list_saves, named_save_path, saves_dir};
use starstrata::launcher::options::Options;
use starstrata::launcher::save_system::{load_game, save_game};
use starstrata::render::ui::{EscapeEffect, EscapeMenu, UiElement, ViewSettings};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::glue::{load_graphics_assets, start_camera};
use super::screens::{as_key, Cx, Outcome, Screen};
use super::state::UiState;
use super::ui_scale;
use crate::app::winit_input::{help_lines, WinitInputHandler};

/// Open the escape menu (pausing the game): its controls page built from
/// the key bindings, its load page from the saves on disk.
pub(super) fn open(handler: &mut WinitInputHandler, ui: &mut UiState) {
    handler.release_held_movement();
    let saves = saves_on_disk(ui);
    ui.screens.push(EscapeMenu::open(
        ui.settings,
        help_lines(),
        saves,
        ui.save_name.clone(),
    ));
}

/// Open the escape menu on its load page (the death screen's "Load save").
pub(super) fn open_load(ui: &mut UiState) {
    let saves = saves_on_disk(ui);
    ui.screens.push(EscapeMenu::open_load(
        ui.settings,
        help_lines(),
        saves,
        ui.save_name.clone(),
    ));
}

/// The saves on disk, newest first; none (saying why) when they can't be
/// listed.
fn saves_on_disk(ui: &mut UiState) -> Vec<String> {
    list_saves(&saves_dir()).unwrap_or_else(|e| {
        ui.say(format!("Could not list saves: {e}"));
        Vec::new()
    })
}

impl Screen for EscapeMenu {
    fn elements(&self, _engine: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement> {
        vec![self.element(backend.width(), backend.height())]
    }

    /// It lists saves, which are called what the player called them.
    fn names_things(&self) -> bool {
        false
    }

    fn selected(&mut self) -> Option<&mut usize> {
        Some(&mut self.menu.selected)
    }

    fn handle(
        &mut self,
        input: StarstrataInput,
        click: Option<(f32, f32)>,
        cx: &mut Cx,
    ) -> Outcome {
        let Some(input) = as_key(self, input, click, cx) else {
            return Outcome::Stay;
        };
        match EscapeMenu::handle(self, input) {
            EscapeEffect::None => Outcome::Stay,
            EscapeEffect::Resume => Outcome::Close,
            EscapeEffect::Quit => Outcome::Quit,
            EscapeEffect::View(view) => {
                set_view(view, cx.backend, cx.ui);
                Outcome::Stay
            }
            EscapeEffect::Save { name, then_quit } => save(&name, then_quit, cx.engine, cx.ui),
            EscapeEffect::Load(name) => load(&name, cx.engine, cx.backend, cx.ui),
        }
    }

    fn blocks_held_zoom(&self) -> bool {
        true
    }

    fn pauses_game(&self) -> bool {
        true
    }

    fn wants_text(&self) -> bool {
        EscapeMenu::wants_text(self)
    }
}

/// Keep the settings in the options file and show a new start zoom now (the
/// menus follow by themselves, [`ui_scale::follow`]).
fn set_view(view: ViewSettings, backend: &mut RenderBackend, ui: &mut UiState) {
    let was = std::mem::replace(&mut ui.settings, view);
    if view.start_zoom != was.start_zoom {
        ui_scale::start_zoom(backend, ui);
    }
    if let Err(e) = Options::save_view(&ui.options_path, view.start_zoom, view.menu_size) {
        ui.say(format!("Could not save settings: {e}"));
    }
}

/// Save the game as `name` and resume, or quit when `then_quit`. A failed
/// save says why and stays on the save page.
fn save(name: &str, then_quit: bool, engine: &GameEngine, ui: &mut UiState) -> Outcome {
    match save_game(engine, &named_save_path(&saves_dir(), name)) {
        Ok(()) => {
            ui.save_name = name.to_string();
            ui.say(format!("Saved \"{name}\""));
            if then_quit {
                Outcome::Quit
            } else {
                Outcome::Close
            }
        }
        Err(e) => {
            ui.say(format!("Could not save: {e}"));
            Outcome::Stay
        }
    }
}

/// Load the save named `name` in place of the game being played, and
/// resume it with every screen closed. A failed load says why and leaves
/// the game as it was.
fn load(
    name: &str,
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    ui: &mut UiState,
) -> Outcome {
    let loaded = match load_game(&named_save_path(&saves_dir(), name)) {
        Ok(loaded) => loaded,
        Err(e) => {
            ui.say(format!("Could not load \"{name}\": {e}"));
            return Outcome::Stay;
        }
    };
    replace_game(loaded, engine, backend, ui);
    ui.save_name = name.to_string();
    ui.say(format!("Loaded \"{name}\""));
    Outcome::Close
}

/// Play `next` in place of the game being played (a load, a new game),
/// with every screen closed.
pub(super) fn replace_game(
    mut next: GameEngine,
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    ui: &mut UiState,
) {
    next.set_debug(engine.debug());
    *engine = next;
    load_graphics_assets(backend, engine.defs());
    start_camera(backend, engine);
    ui.screens.clear();
    ui.hover = None;
    ui.helm_sent = None;
    ui.possession = Default::default();
    ui.selection = Default::default();
    ui.alerts = Default::default();
    ui.pointer = Default::default();
    ui.resources.tally.forget();
    ui.time = Default::default();
    ui.reorient.clear();
    ui.landing.clear();
    ui.suit = Default::default();
}
