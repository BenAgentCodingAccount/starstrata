//! The free camera's bar along the bottom of the window
//! ([`starstrata::render::rts_bar`] lays it out and draws it): what it
//! shows, from the engine and the window's state, and what a click on it
//! does. Shown only with nobody possessed.
//!
//! - Build (B) opens the build palette; Deconstruct and Cancel take the
//!   mass deconstruct (V) and the drag-cancel (C) tool in hand (a second
//!   click puts it away).
//! - Map (M) opens the system map.
//! - Alarm (U) raises the alarm, or calls it off.
//! - Trade (J) opens the trade window, with a trader docked.
//! - Launch ship opens the ship window, with a ship being built in view.
//! - A crew chip selects its person (Shift adds or takes them off); two
//!   quick clicks possess them. The mood along its bottom selects them too, and
//!   opens the skills and mood panel at what is on their mind.
//! - A grid tab points the view at that grid ([`GameEngine::look_at_grid`]).
//! - An alert pill points the view at where it is.

use std::time::Instant;

use starstrata::game::GameEngine;
use starstrata::render::rts_bar::{
    bar_elements, bar_rects, bar_top, button_at, BarButton, BarModel, BarTool, CrewChip,
};
use starstrata::render::ui::UiElement;
use starstrata::render::{RenderBackend, StarstrataInput};

use super::build_mode::BuildTool;
use super::build_palette::BuildPalette;
use super::glue::{look_at, start_camera, window_to_fb};
use super::state::UiState;
use super::system_map::SystemMapScreen;
use crate::app::winit_input::WinitInputHandler;

/// How many ticks the alerts are kept before they are looked for again:
/// the air's are found tile by tile.
const ALERT_EVERY: u64 = 10;

/// Look for the alerts again when those kept are old.
pub(super) fn refresh_alerts(engine: &GameEngine, ui: &mut UiState) {
    let now = engine.tick_count();
    ui.alerts.refresh(now, ALERT_EVERY, || engine.alerts());
}

/// What the bar shows now.
pub(super) fn model(engine: &GameEngine, ui: &UiState) -> BarModel {
    let tool = match ui.build.tool {
        BuildTool::None => None,
        BuildTool::Place(_) | BuildTool::StockpileRect(_) | BuildTool::Paint(_) => {
            Some(BarTool::Build)
        }
        BuildTool::DeconstructRect => Some(BarTool::Deconstruct),
        BuildTool::CancelRect => Some(BarTool::Cancel),
    };
    let selected = ui.selection.ids();
    let crew = engine.roster().into_iter().map(|r| {
        let on = selected.contains(&r.id);
        CrewChip {
            mood: r.mood.map(|points| (points, engine.mood_band(points))),
            id: r.id,
            name: r.name,
            condition: r.condition,
            selected: on,
        }
    });
    let view = engine.view_grid();
    let ids = engine.grids_to_look_at().into_iter();
    let grids = ids.filter_map(|id| {
        let grid = engine.grids().get(id)?;
        // A grid in another sector says which.
        let elsewhere = (grid.sector != view.sector).then(|| engine.sector_map().get(grid.sector));
        let label = match elsewhere.flatten() {
            Some(sector) => format!("{} ({})", grid.label(), sector.name),
            None => grid.label(),
        };
        Some((id, label, id == view.id))
    });
    BarModel {
        tool,
        crew: crew.collect(),
        grids: grids.collect(),
        alerts: ui.alerts.get().iter().map(|a| a.kind).collect(),
        skills_open: ui.skills.open,
        resources_open: ui.resources.menu.open,
        alarm: engine.alarm(),
        trader: engine.trader_docked(),
        ship: view.unfinished,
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

/// Every button's box, with nobody possessed.
pub(super) fn bounds(
    engine: &GameEngine,
    backend: &RenderBackend,
    ui: &UiState,
) -> Vec<starstrata::render::ui::Rect> {
    if engine.player().is_some() {
        return Vec::new();
    }
    bar_rects(&model(engine, ui), backend.width(), backend.height())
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
        BarButton::Resources => ui.resources.toggle_menu(),
        BarButton::Production => ui
            .screens
            .push(super::production::ProductionScreen::default()),
        BarButton::Alarm => super::shortcuts::toggle_alarm(engine),
        BarButton::Ship => ui.screens.push(super::screens::ShipScreen::default()),
        BarButton::Trade => super::shortcuts::open_trade(engine, ui),
        BarButton::Map => ui.screens.push(SystemMapScreen::open(engine, false)),
        BarButton::Tool(BarTool::Build) => {
            ui.build.stop();
            ui.screens.push(BuildPalette::open(engine, ui.build.color));
        }
        BarButton::Tool(tool) => {
            let tool = if tool == BarTool::Deconstruct {
                BuildTool::DeconstructRect
            } else {
                BuildTool::CancelRect
            };
            super::shortcuts::take(tool, ui);
        }
        BarButton::Crew(id) => {
            ui.selection.click(Some(id), shift);
            let double = !shift && ui.possession.clicked(id, Instant::now());
            if let Some(who) = engine.body_by_id(id).filter(|_| double) {
                super::possession::possess(who, engine, ui);
            }
        }
        BarButton::Mood(id) => {
            ui.selection.click(Some(id), false);
            ui.skills.show_mood();
        }
        BarButton::Grid(grid) => {
            if engine.look_at_grid(grid) {
                start_camera(backend, engine);
            }
        }
        BarButton::Alert(i) => {
            let Some(alert) = ui.alerts.get().get(i).copied() else {
                return;
            };
            look_at(alert.at, engine, backend);
        }
    }
}

#[cfg(test)]
mod tests;
