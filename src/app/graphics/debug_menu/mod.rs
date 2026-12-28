//! The debug menu in the window ([`starstrata::render::ui::DebugTool`]
//! lists it): F1 opens and closes it, a click on a row does what that
//! row's own key does, its close button closes it. It sits over the other panels and the game goes on
//! around it.

use starstrata::game::GameEngine;
use starstrata::render::atmos_colors::AtmosOverlayMode;
use starstrata::render::ui::widgets::close_button;
use starstrata::render::ui::{
    debug_menu_elements, debug_menu_rect, debug_tool_at, DebugMenuView, DebugTool, UiElement,
};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::game_input::handle_game_input;
use super::glue::window_to_fb;
use super::state::{UiState, ViewToggles};
use crate::app::winit_input::WinitInputHandler;

/// The views in `view` that are on.
fn views_on(view: &ViewToggles) -> Vec<DebugTool> {
    let on = |tool: &DebugTool| match tool {
        DebugTool::Readout => view.debug_overlay,
        DebugTool::CrewPaths => view.path_debug,
        DebugTool::Pressure => view.atmos == AtmosOverlayMode::Pressure,
        DebugTool::Temperature => view.atmos == AtmosOverlayMode::Temperature,
        DebugTool::Subfloor => view.subfloor,
        DebugTool::Lighting => view.lighting,
        _ => false,
    };
    DebugTool::VIEWS.into_iter().filter(on).collect()
}

/// The menu, while it is open.
pub(super) fn elements(
    engine: &GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &UiState,
) -> Vec<UiElement> {
    if !ui.debug_menu {
        return Vec::new();
    }
    let cursor = handler.cursor.filter(|_| !ui.screens.any_open());
    let cursor = cursor.map(|(x, y)| pixel(window_to_fb(handler, backend, x as i32, y as i32)));
    let view = DebugMenuView {
        on: views_on(&ui.view),
        possessed: engine.player().is_some(),
    };
    debug_menu_elements(&view, win(backend), cursor)
}

/// Whether framebuffer pixel `fb` is on the open menu.
pub(super) fn covers(fb: (f32, f32), backend: &RenderBackend, ui: &UiState) -> bool {
    let (x, y) = pixel(fb);
    ui.debug_menu && debug_menu_rect(win(backend)).contains(x, y)
}

/// Take `input` if it is F1 or a click on the open menu; a left click does
/// what its row says. Returns whether it was taken.
pub(super) fn click(
    input: StarstrataInput,
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    handler: &mut WinitInputHandler,
    ui: &mut UiState,
) -> bool {
    use StarstrataInput as I;
    let (x, y) = match input {
        I::ToggleDebugMenu => {
            ui.debug_menu = !ui.debug_menu;
            return true;
        }
        I::MouseLeft { x, y } | I::MouseRight { x, y } => (x, y),
        _ => return false,
    };
    let fb = window_to_fb(handler, backend, x, y);
    if !covers(fb, backend, ui) {
        return false;
    }
    if !matches!(input, I::MouseLeft { .. }) {
        return true;
    }
    let (px, py) = pixel(fb);
    if close_button(debug_menu_rect(win(backend))).contains(px, py) {
        ui.debug_menu = false;
    } else if let Some(tool) = debug_tool_at(win(backend), (px, py)) {
        use_tool(tool, engine, backend, handler, ui);
    }
    true
}

/// Do what `tool`'s row says.
fn use_tool(
    tool: DebugTool,
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    handler: &mut WinitInputHandler,
    ui: &mut UiState,
) {
    use StarstrataInput as I;
    let input = match tool {
        DebugTool::Pressure => return ui.view.atmos.toggle(AtmosOverlayMode::Pressure),
        DebugTool::Temperature => return ui.view.atmos.toggle(AtmosOverlayMode::Temperature),
        DebugTool::Readout => I::ToggleDebugOverlay,
        DebugTool::CrewPaths => I::TogglePathDebug,
        DebugTool::Subfloor => I::ToggleSubfloorView,
        DebugTool::Lighting => I::ToggleLighting,
        DebugTool::NextGrid => I::DebugBoardNextGrid,
        DebugTool::Hurt => I::DebugHurt,
        DebugTool::Heal => I::DebugHeal,
        DebugTool::Raiders => I::DebugSpawnRaiders,
        DebugTool::RaidShip => I::DebugRaidShip,
        DebugTool::Meteoroids => return engine.debug_meteoroids(),
        DebugTool::Fire => I::DebugStartFire,
    };
    handle_game_input(input, engine, backend, handler, ui);
}

fn win(backend: &RenderBackend) -> (u32, u32) {
    (backend.width(), backend.height())
}

fn pixel((x, y): (f32, f32)) -> (i32, i32) {
    (x as i32, y as i32)
}

#[cfg(test)]
mod tests;
