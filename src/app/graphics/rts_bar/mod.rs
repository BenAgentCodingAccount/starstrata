//! The free camera's bar along the bottom of the window
//! ([`starstrata::render::rts_bar`] lays it out and draws it): what it
//! shows, from the engine and the window's state, and what a click on it
//! does. Shown only in the free camera.
//!
//! - Build (B) opens the build palette; Deconstruct and Cancel take the
//!   mass deconstruct (V) and the drag-cancel (C) tool in hand (a second
//!   click puts it away).
//! - Map (M) opens the system map.
//! - Alarm (U) raises the alarm, or calls it off.
//! - Trade (J) opens the trade window, with a trader docked.
//! - Ship opens the ship window, with a ship being built in view.
//! - Crew (K) opens the panel about the selected, Schedule everyone's hours.
//! - A crew card selects its person and has the camera go to them and stay
//!   with them ([`super::follow`]); with Shift it only adds or takes them
//!   off. Two quick clicks possess them. The mood along its bottom does the same, and
//!   opens the skills and mood panel at what is on their mind.
//! - A grid tab points the view at that grid ([`GameEngine::look_at_grid`]).

use std::time::Instant;

use starstrata::game::defs::Who;
use starstrata::game::view::Condition;
use starstrata::game::GameEngine;
use starstrata::render::rts_bar::{
    bar_elements, bar_rects, bar_top, button_at, BarButton, BarModel, BarTool, CrewChip, Trouble,
};
use starstrata::render::ui::{Page, UiElement};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::build_mode::BuildTool;
use super::build_palette::BuildPalette;
use super::glue::{start_camera, window_to_fb};
use super::state::UiState;
use super::system_map::SystemMapScreen;
use crate::app::winit_input::WinitInputHandler;

/// What the bar shows now.
pub(super) fn model(engine: &GameEngine, ui: &UiState) -> BarModel {
    let tool = match ui.build.tool {
        BuildTool::None => None,
        BuildTool::Place(_)
        | BuildTool::StockpileRect(_)
        | BuildTool::Paint(_)
        | BuildTool::Stencil(..) => Some(BarTool::Build),
        BuildTool::DeconstructRect => Some(BarTool::Deconstruct),
        BuildTool::CancelRect => Some(BarTool::Cancel),
    };
    let selected = ui.selection.ids();
    let crew = engine.roster().into_iter().map(|r| {
        let trouble = [
            (r.condition == Condition::Down, Trouble::Down),
            (r.bleeding, Trouble::Bleeding),
            (r.broken, Trouble::Breakdown),
        ];
        let badge = engine.defs().character(Who::Crew, r.role);
        let badge = badge.and_then(|c| c.badge);
        CrewChip {
            mood: r.mood.map(|points| (points, engine.mood_band(points))),
            id: r.id,
            job: badge.and_then(|b| ui.resources.icons.as_ref()?.get(b)),
            health: r.health,
            trouble: trouble.into_iter().find(|t| t.0).map(|t| t.1),
            selected: selected.contains(&r.id),
            name: r.name,
        }
    });
    let view = engine.view_grid();
    let ids = engine.grids_to_look_at().into_iter();
    let grids = ids.filter_map(|id| {
        let grid = engine.grids().get(id)?;
        // A grid in another sector says which.
        Some((id, engine.where_is(grid), id == view.id))
    });
    BarModel {
        tool,
        crew: crew.collect(),
        grids: grids.collect(),
        skills_open: ui.skills.open_page().is_some_and(|p| p != Page::Schedule),
        schedule_open: ui.skills.open_page() == Some(Page::Schedule),
        resources_open: ui.resources.menu.open,
        alarm: engine.alarm(),
        trader: engine.trader_docked(),
        ship: view.unfinished,
    }
}

/// The bar, in the free camera.
pub(super) fn elements(
    engine: &GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &UiState,
) -> Vec<UiElement> {
    if !engine.is_camera_free() {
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

/// The bar's top edge, in the free camera: what sits at the bottom of
/// the window goes above it.
pub(super) fn top(engine: &GameEngine, backend: &RenderBackend, ui: &UiState) -> Option<u32> {
    let (w, h) = (backend.width(), backend.height());
    engine
        .is_camera_free()
        .then(|| bar_top(&model(engine, ui), w, h))
}

/// The bottom edge of the row of places at the top, while it shows.
pub(super) fn places_bottom(
    engine: &GameEngine,
    backend: &RenderBackend,
    ui: &UiState,
) -> Option<i32> {
    let bar = engine.is_camera_free().then(|| model(engine, ui))?;
    starstrata::render::rts_bar::places_bottom(&bar, backend.width())
}

/// Every button's box, in the free camera.
pub(super) fn bounds(
    engine: &GameEngine,
    backend: &RenderBackend,
    ui: &UiState,
) -> Vec<starstrata::render::ui::Rect> {
    if !engine.is_camera_free() {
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
    if !engine.is_camera_free() {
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
        BarButton::Skills => ui.skills.toggle_person(),
        BarButton::Schedule => ui.skills.toggle_schedule(),
        BarButton::Resources => ui.resources.toggle_menu(),
        BarButton::Production => ui
            .screens
            .push(super::production::ProductionScreen::default()),
        BarButton::Alarm => super::shortcuts::toggle_alarm(engine),
        BarButton::Ship if !engine.view_grid().unfinished => {
            ui.say("No ship is being built here");
        }
        BarButton::Ship => ui.screens.push(super::screens::ShipScreen::default()),
        BarButton::Trade => super::shortcuts::open_trade(engine, ui),
        BarButton::Map => ui.screens.push(SystemMapScreen::open(engine, false)),
        BarButton::Tool(BarTool::Build) => {
            ui.build.stop();
            let palette = BuildPalette::open(engine, ui.build.color);
            ui.screens.push(palette.choosing(&ui.build.makes));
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
            if !shift {
                super::follow::start(id, engine, backend, ui);
            }
            let double = !shift && ui.possession.clicked(id, Instant::now());
            if let Some(who) = engine.body_by_id(id).filter(|_| double) {
                super::possession::possess(who, engine, ui);
            }
        }
        BarButton::Mood(id) => {
            ui.selection.click(Some(id), false);
            super::follow::start(id, engine, backend, ui);
            ui.skills.show_mood();
        }
        BarButton::Grid(grid) => {
            if engine.look_at_grid(grid) {
                start_camera(backend, engine);
            }
        }
    }
}

#[cfg(test)]
mod tests;
