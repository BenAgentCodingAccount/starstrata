//! Composing one frame: the world snapshot plus overlays, open screens,
//! hover, the action bar and the transient message.

use std::time::Duration;

use starstrata::game::GameEngine;
use starstrata::render::atmos_colors::AtmosOverlayMode;
use starstrata::render::graphics::debug_overlay_text;
use starstrata::render::snapshot::RenderSnapshot;
use starstrata::render::ui::{Anchor, UiElement};
use starstrata::render::RenderBackend;

use super::glue::{camera, fit_on_screen, tile_at_cursor};
use super::state::UiState;
use crate::app::winit_input::WinitInputHandler;

/// Text size of the overlays and messages (hundredths of a pixel).
const TEXT_SIZE: u32 = 1600;

/// Build the frame for now, with moving grids posed `blend` of the way
/// through the tick in progress.
pub(super) fn compose_frame(
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &mut UiState,
    blend: u32,
) -> RenderSnapshot {
    let mut snapshot = starstrata::render::build_snapshot_blended(engine, blend);
    // A grid whose tree's up just changed swings to it.
    ui.reorient.apply(&mut snapshot, std::time::Instant::now());
    // The screen's up is the player's dock tree's up (as it swings, aboard).
    if let Some(cam) = camera(backend) {
        cam.set_turn(snapshot.grids.view_turn());
    }
    snapshot.atmos_overlay = ui.view.atmos;
    snapshot.lighting_enabled = ui.view.lighting;
    push_atmos_legend(&mut snapshot);
    // Path dots go first so they draw behind the overlay and menus.
    if ui.view.path_debug {
        push_crew_paths(&mut snapshot);
    }
    if ui.view.debug_overlay {
        push_debug_overlay(&mut snapshot, backend);
    }
    push_screens(&mut snapshot, backend, ui);
    update_hover(engine, backend, handler, ui);
    push_hover(&mut snapshot, backend, ui);
    if let Some(action) = &snapshot.player_action {
        let bar =
            starstrata::render::ui::action_bar_elements(action, backend.width(), backend.height());
        snapshot.ui.extend(bar);
    }
    snapshot.ui.push(starstrata::render::hud::level_badge(
        snapshot.level,
        backend.width(),
    ));
    push_message(&mut snapshot, backend, ui);
    snapshot
}

/// The F5 legend, while the atmosphere overlay is on.
fn push_atmos_legend(snapshot: &mut RenderSnapshot) {
    let label = match snapshot.atmos_overlay {
        AtmosOverlayMode::Off => return,
        AtmosOverlayMode::Pressure => "Overlay: pressure (F5)",
        AtmosOverlayMode::Temperature => "Overlay: temperature (F5)",
    };
    snapshot.ui.push(UiElement::Text {
        x: 10,
        y: 10,
        size: TEXT_SIZE,
        color: (255, 255, 255, 255),
        text: label.to_string(),
    });
}

/// F4: each crew member's path as dots, coloured by role.
fn push_crew_paths(snapshot: &mut RenderSnapshot) {
    for crew in &snapshot.crew {
        if crew.path.is_empty() {
            continue;
        }
        let color = match crew.role {
            "engineer" => (80, 200, 255, 160),
            "quartermaster" => (255, 180, 60, 160),
            _ => (200, 200, 200, 160),
        };
        snapshot.ui.push(UiElement::WorldDots {
            tiles: crew.path.clone(),
            color,
        });
    }
}

/// F3: the debug text in the top-left corner.
fn push_debug_overlay(snapshot: &mut RenderSnapshot, backend: &mut RenderBackend) {
    let Some(cam) = camera(backend) else {
        return;
    };
    let lines = debug_overlay_text(snapshot, cam)
        .lines()
        .map(str::to_string)
        .collect();
    snapshot.ui.push(UiElement::TextBlock {
        anchor: Anchor::TopLeft,
        x: 10,
        y: 10,
        lines,
        size: TEXT_SIZE,
    });
}

/// Every open screen, in drawing order.
fn push_screens(snapshot: &mut RenderSnapshot, backend: &mut RenderBackend, ui: &UiState) {
    let (w, h) = (backend.width(), backend.height());
    let screens = &ui.screens;
    if let Some(screen) = &screens.inventory {
        let elements = screen.elements(&snapshot.inventory, w, h);
        snapshot.ui.extend(elements);
    }
    if let Some(screen) = &screens.pickup {
        let elements = screen.elements(&snapshot.ground_items, w, h);
        snapshot.ui.extend(elements);
    }
    if let Some(screen) = &screens.build {
        snapshot.ui.extend(screen.elements(w, h));
    }
    if let Some(screen) = &screens.helm {
        snapshot.ui.extend(screen.elements(w, h));
    }
    if let Some(menu) = &screens.context {
        let outline = starstrata::render::mouse::outline_element(menu.look.x, menu.look.y);
        snapshot.ui.insert(0, outline);
        snapshot.ui.push(fit_on_screen(backend, menu.element()));
    }
    if let Some(screen) = &screens.look {
        snapshot.ui.push(screen.element(w, h));
    }
    if let Some(menu) = &screens.escape {
        snapshot.ui.push(menu.element(w, h));
    }
}

/// Refresh the hovered tile's look when the cursor moved to another tile or
/// the game ticked. Nothing is hovered while a screen is open.
fn update_hover(
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &mut UiState,
) {
    let hovered = handler
        .cursor
        .filter(|_| !ui.screens.any_open())
        .and_then(|cursor| tile_at_cursor(handler, backend, cursor));
    let Some(tile) = hovered else {
        ui.hover = None;
        return;
    };
    let tick = engine.tick_count();
    let fresh = matches!(&ui.hover, Some((t, k, _)) if *t == tile && *k == tick);
    if !fresh {
        ui.hover = engine
            .look_at(tile.0, tile.1)
            .map(|look| (tile, tick, look));
    }
}

/// The hovered tile's outline, and its description in the bottom-right.
fn push_hover(snapshot: &mut RenderSnapshot, backend: &RenderBackend, ui: &UiState) {
    let Some((_, _, look)) = &ui.hover else {
        return;
    };
    let outline = starstrata::render::mouse::outline_element(look.x, look.y);
    snapshot.ui.insert(0, outline);
    let lines = starstrata::render::mouse::tooltip_lines(
        look,
        ui.view.debug_overlay,
        !snapshot.lighting_enabled,
    );
    snapshot.ui.push(starstrata::render::mouse::tooltip_element(
        lines,
        backend.width(),
        backend.height(),
    ));
}

/// The transient message, centred near the bottom (above the action bar
/// while it shows).
fn push_message(snapshot: &mut RenderSnapshot, backend: &RenderBackend, ui: &mut UiState) {
    let Some(text) = ui.current_message() else {
        return;
    };
    // Anchor::Center puts the block's middle at (x, y): keep y well above
    // the bottom edge or half the text is drawn off-screen.
    let y = if snapshot.player_action.is_some() {
        starstrata::render::ui::action_bar_top(backend.height()).saturating_sub(64)
    } else {
        backend.height().saturating_sub(48)
    };
    snapshot.ui.push(UiElement::TextBlock {
        anchor: Anchor::Center,
        x: (backend.width() / 2) as i32,
        y,
        lines: vec![text.to_string()],
        size: TEXT_SIZE,
    });
}

/// How long a frame may wait for input while a grid moves (about 60
/// frames/s), so frames between ticks can draw it gliding.
pub(super) const FRAME_INTERVAL: Duration = Duration::from_millis(16);
