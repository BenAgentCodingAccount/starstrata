//! The free camera's bar along the bottom of the window
//! ([`starstrata::render::rts_bar`] lays it out and draws it): what it
//! shows, from the engine and the window's state, and what a click on it
//! does. Shown only with nobody possessed.
//!
//! - Build (B) opens the build palette; Deconstruct and Cancel take the
//!   mass deconstruct and the drag-cancel tool in hand (a second click
//!   puts it away).
//! - A crew chip selects its person (Shift adds or takes them off); two
//!   quick clicks possess them.
//! - A grid tab points the view at that grid ([`GameEngine::look_at_grid`]).
//! - An alert pill points the view at where it is.

use std::time::Instant;

use starstrata::game::view::Alert;
use starstrata::game::GameEngine;
use starstrata::render::rts_bar::{bar_elements, bar_top, button_at, BarButton, BarModel, BarTool};
use starstrata::render::ui::UiElement;
use starstrata::render::{RenderBackend, StarstrataInput};

use super::build_mode::{BuildMode, BuildPalette, BuildTool};
use super::glue::{camera, start_camera, window_to_fb};
use super::state::UiState;
use crate::app::winit_input::WinitInputHandler;

/// How many ticks the alerts are kept before they are looked for again:
/// the air's are found tile by tile.
const ALERT_EVERY: u64 = 10;

/// The alerts last found, and the tick they were found on. Never saved.
#[derive(Debug, Default)]
pub(super) struct AlertCache {
    found_at: Option<u64>,
    alerts: Vec<Alert>,
}

impl AlertCache {
    /// Look for the alerts again if they are [`ALERT_EVERY`] ticks old
    /// (or from another game: the tick went back).
    pub fn refresh(&mut self, engine: &GameEngine) {
        let now = engine.tick_count();
        let stale = self
            .found_at
            .is_none_or(|at| now < at || now >= at + ALERT_EVERY);
        if stale {
            self.alerts = engine.alerts();
            self.found_at = Some(now);
        }
    }
}

/// What the bar shows now.
pub(super) fn model(engine: &GameEngine, ui: &UiState) -> BarModel {
    let tool = match ui.build.tool {
        BuildTool::None => None,
        BuildTool::Place(_) | BuildTool::StockpileRect(_) => Some(BarTool::Build),
        BuildTool::DeconstructRect => Some(BarTool::Deconstruct),
        BuildTool::CancelRect => Some(BarTool::Cancel),
    };
    let selected = ui.selection.ids();
    let crew = engine.roster().into_iter().map(|r| {
        let on = selected.contains(&r.id);
        (r.id, r.name.to_string(), r.condition, on)
    });
    let view = engine.view_grid().id;
    let grids = engine
        .grids()
        .iter()
        .map(|g| (g.id, g.label(), g.id == view));
    BarModel {
        tool,
        crew: crew.collect(),
        grids: grids.collect(),
        alerts: ui.alerts.alerts.iter().map(|a| a.kind).collect(),
        skills_open: ui.skills.open,
    }
}

/// The bar, with nobody possessed.
pub(super) fn elements(
    engine: &GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &UiState,
) -> Vec<UiElement> {
    if engine.player().is_some() {
        return Vec::new();
    }
    let cursor = handler.cursor.filter(|_| !ui.screens.any_open());
    let cursor = cursor.map(|(x, y)| {
        let (fx, fy) = window_to_fb(handler, backend, x as i32, y as i32);
        (fx as i32, fy as i32)
    });
    let (w, h) = (backend.width(), backend.height());
    bar_elements(&model(engine, ui), w, h, cursor)
}

/// The bar's top edge, with nobody possessed: what sits at the bottom of
/// the window goes above it.
pub(super) fn top(engine: &GameEngine, backend: &RenderBackend, ui: &UiState) -> Option<u32> {
    let (w, h) = (backend.width(), backend.height());
    engine
        .player()
        .is_none()
        .then(|| bar_top(&model(engine, ui), w, h))
}

/// Whether framebuffer pixel `fb` is on the bar: the world under it is not
/// hovered.
pub(super) fn covers(
    fb: (f32, f32),
    engine: &GameEngine,
    backend: &RenderBackend,
    ui: &UiState,
) -> bool {
    under(fb, engine, backend, ui).is_some()
}

fn under(
    (x, y): (f32, f32),
    engine: &GameEngine,
    backend: &RenderBackend,
    ui: &UiState,
) -> Option<BarButton> {
    if engine.player().is_some() {
        return None;
    }
    let (w, h) = (backend.width(), backend.height());
    button_at(&model(engine, ui), w, h, (x as i32, y as i32))
}

/// Take `input` if it is a click on the bar (a right click there does
/// nothing). Returns whether it was taken.
pub(super) fn click(
    input: StarstrataInput,
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &mut UiState,
) -> bool {
    use StarstrataInput as I;
    let (I::MouseLeft { x, y } | I::MouseRight { x, y }) = input else {
        return false;
    };
    let fb = window_to_fb(handler, backend, x, y);
    let Some(button) = under(fb, engine, backend, ui) else {
        return false;
    };
    if matches!(input, I::MouseLeft { .. }) {
        press(button, engine, backend, handler.modifiers.shift_key(), ui);
    }
    true
}

/// A left click on `button`.
fn press(
    button: BarButton,
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    shift: bool,
    ui: &mut UiState,
) {
    match button {
        BarButton::Skills => ui.skills.toggle(),
        BarButton::Tool(BarTool::Build) => {
            ui.build.stop();
            ui.screens.push(BuildPalette::open(engine.defs()));
        }
        BarButton::Tool(tool) => {
            let tool = if tool == BarTool::Deconstruct {
                BuildTool::DeconstructRect
            } else {
                BuildTool::CancelRect
            };
            if ui.build.tool == tool {
                ui.build.stop();
            } else {
                ui.build = BuildMode::with(tool);
            }
        }
        BarButton::Crew(id) => {
            ui.selection.click(Some(id), shift);
            let double = !shift && ui.possession.clicked(id, Instant::now());
            if let Some(who) = engine.body_by_id(id).filter(|_| double) {
                super::possession::possess(who, engine, ui);
            }
        }
        BarButton::Grid(grid) => {
            if engine.look_at_grid(grid) {
                start_camera(backend, engine);
            }
        }
        BarButton::Alert(i) => {
            let Some(alert) = ui.alerts.alerts.get(i).copied() else {
                return;
            };
            if engine.look_at_place(alert.at) {
                if let Some(cam) = camera(backend) {
                    let (x, y) = (f32::from(alert.at.x), f32::from(alert.at.y));
                    cam.set_position(x + 0.5, y + 0.5);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
