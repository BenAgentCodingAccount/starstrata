//! Composing one frame: the world snapshot plus overlays, open screens,
//! hover, the action bar and the transient message.

use std::time::Duration;

use starstrata::game::world::Position;
use starstrata::game::GameEngine;
use starstrata::render::atmos_colors::AtmosOverlayMode;
use starstrata::render::graphics::debug_overlay_text;
use starstrata::render::snapshot::RenderSnapshot;
use starstrata::render::ui::widgets::Rich;
use starstrata::render::ui::{Anchor, Lexicon, UiElement};
use starstrata::render::RenderBackend;

use super::glue::{camera, tile_at_cursor, window_to_fb};
use super::layers;
use super::state::UiState;
use crate::app::winit_input::WinitInputHandler;

/// Text size of the overlays and messages (hundredths of a pixel).
const TEXT_SIZE: u32 = 1600;

/// How fast the stars go by a ship under way, in tiles a tick.
const STARS_PASS: f32 = 1.6;

/// How far the ship in view has gone by the stars; 0 for what stays where it
/// is.
fn gone_by(engine: &GameEngine, blend: u32) -> f32 {
    let under_way = engine.view_grid().sector.is_under_way();
    // Not so many that a float can't tell one from the next.
    let ticks = (engine.tick_count() % 100_000) as f32 + blend as f32 / 65536.0;
    if under_way {
        ticks * STARS_PASS
    } else {
        0.0
    }
}

/// Build the frame for now, with moving grids posed `blend` of the way
/// through the tick in progress.
pub(super) fn compose_frame(
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &mut UiState,
    blend: u32,
) -> RenderSnapshot {
    let mut snapshot = ui.world.snapshot(engine, blend);
    // A grid whose tree's up just changed swings to it.
    let now = std::time::Instant::now();
    ui.reorient.apply(&mut snapshot, now);
    ui.landing.apply(&mut snapshot, engine, now);
    ui.shots.apply(&mut snapshot, engine, blend, now);
    ui.flames.apply(&mut snapshot, engine, now);
    ui.drilling.apply(&mut snapshot, engine, now);
    ui.exhaust.apply(&mut snapshot, engine, now);
    ui.turret_heads.apply(&mut snapshot, engine, now);
    let preview = super::build_mode::preview(engine, backend, handler, ui);
    let mut plans = preview.plans;
    let blocked = plans.iter().any(|p| p.can_be_built() && p.front_blocked);
    plans.extend(ui.screens.iter().flat_map(|s| s.plans(engine)));
    starstrata::render::build_preview::push_plan_preview(&mut snapshot, engine, &plans);
    starstrata::render::build_preview::push_build_preview(&mut snapshot, engine, &preview.tiles);
    starstrata::render::build_preview::push_paint_preview(&mut snapshot, engine, &preview.paint);
    // The screen's up is the player's dock tree's up (as it swings, aboard).
    if let Some(cam) = camera(backend) {
        cam.set_turn(snapshot.grids.view_turn());
        cam.set_travel(gone_by(engine, blend));
        super::camera_mode::glide(cam, snapshot.grids.afloat);
        if ui.screens.iter().any(|s| s.beside_them()) {
            super::camera_mode::make_room(cam, engine, snapshot.grids.afloat);
        }
        // Only the free camera selects: the rings and orders wait while
        // someone is possessed.
        if engine.is_camera_free() {
            let selected = ui.selection.ids();
            starstrata::render::selection::push_rings(&mut snapshot, engine, selected, cam.zoom());
            let picked = ui.picks.ids();
            starstrata::render::selection::push_picked(&mut snapshot, engine, picked, cam.zoom());
            starstrata::render::order_lines::push_order_lines(
                &mut snapshot,
                engine,
                selected,
                cam.zoom(),
            );
        }
    }
    snapshot.atmos_overlay = ui.view.atmos;
    snapshot.lighting_enabled = ui.view.lighting;
    snapshot.laid.show_all = ui.sees_under_floors();
    ui.sight = ui.sight_cache.look_around(engine, &snapshot);
    snapshot.grids.sight = ui.sight.clone();
    if let Some(cam) = camera(backend) {
        starstrata::render::mood_marks::push_mood_marks(&mut snapshot, engine, cam);
        starstrata::render::job_bars::push_job_bars(&mut snapshot, engine, cam);
        starstrata::render::lot_notes::push_lot_notes(&mut snapshot, engine, cam);
    }
    let rock = super::rock_pointer::pointed(engine, backend, handler, ui);
    starstrata::render::rock_marks::push_rock_marks(&mut snapshot, engine, rock);
    super::pointer::push(&mut snapshot, engine, backend, ui);
    let below = super::rts_bar::places_bottom(engine, backend, ui);
    // Clear of the row of shapes too.
    let under_shapes = super::shape_bar::bottom(engine, backend, ui).or(below);
    push_atmos_legend(&mut snapshot, backend.width(), under_shapes);
    // Path dots go first so they draw behind the overlay and menus.
    if ui.view.path_debug {
        push_crew_paths(&mut snapshot);
    }
    if ui.view.debug_overlay {
        push_debug_overlay(&mut snapshot, backend);
    }
    // The health doll, under the inventory and screens.
    if let Some(view) = engine.player().and_then(|p| engine.health_of(p)) {
        let size = (backend.width(), backend.height());
        let doll = starstrata::render::health_hud::health_doll(&view, size, ui.target);
        snapshot.ui.extend(doll);
    }
    let suit = super::suit_panel::elements(engine, backend, handler, ui);
    snapshot.ui.extend(suit);
    // The helm's display, under what someone opens.
    let helm = super::helm_panel::elements(engine, backend, handler, ui);
    snapshot.ui.extend(helm);
    let top = super::top_hud::elements(snapshot.level, engine, backend, handler, ui);
    snapshot.ui.extend(top);
    // The resource readout, under the inventory too.
    super::resource_panel::refresh(engine, backend, ui);
    let resources = super::resource_panel::elements(engine, backend, handler, ui);
    snapshot.ui.extend(resources);
    // The log is always there: the windows someone opens go over it.
    super::activity_panel::refresh(engine, ui);
    let log = super::activity_panel::elements(engine, backend, handler, ui);
    snapshot.ui.extend(log);
    push_inventory(&mut snapshot, engine, backend, handler, ui);
    update_hover(engine, backend, handler, ui);
    push_hover(&mut snapshot, engine, backend, (ui, rock));
    let dragged = ui.selection.box_elements(handler, backend);
    snapshot.ui.extend(dragged);
    if let Some(action) = &snapshot.player_action {
        let bar =
            starstrata::render::ui::action_bar_elements(action, backend.width(), backend.height());
        snapshot.ui.extend(bar);
    }
    let bar = super::rts_bar::elements(engine, backend, handler, ui);
    snapshot.ui.extend(bar);
    let picks = super::picks::elements(engine, backend, handler, ui);
    snapshot.ui.extend(picks);
    let skills = super::skills_panel::elements(engine, backend, handler, ui);
    snapshot.ui.extend(skills);
    let person = super::person_bar::elements(engine, backend, handler, ui);
    snapshot.ui.extend(person);
    let tool = super::build_mode::badge(engine.defs(), &ui.build, blocked);
    if let Some(text) = tool.or_else(|| ui.picks.badge(engine)) {
        let badge = starstrata::render::hud::tool_badge(text, backend.width(), below);
        snapshot.ui.push(badge);
    }
    let shapes = super::shape_bar::elements(engine, backend, handler, ui);
    snapshot.ui.extend(shapes);
    super::alerts_panel::refresh(engine, ui);
    let alerts = super::alerts_panel::elements(engine, backend, handler, ui);
    snapshot.ui.extend(alerts);
    // Over every other panel.
    let debug = super::debug_menu::elements(engine, backend, handler, ui);
    snapshot.ui.extend(debug);
    // An open screen has all the input, so it is over them all.
    push_screens(&mut snapshot, engine, backend, ui);
    push_message(&mut snapshot, engine, backend, ui);
    push_crosshair(&mut snapshot, engine, backend, handler, ui);
    snapshot
}

/// The F5 legend, while the atmosphere overlay is on.
fn push_atmos_legend(snapshot: &mut RenderSnapshot, win_w: u32, below: Option<i32>) {
    let label = match snapshot.atmos_overlay {
        AtmosOverlayMode::Off => return,
        AtmosOverlayMode::Pressure => "Overlay: pressure  ·  F5 for the next",
        AtmosOverlayMode::Temperature => "Overlay: temperature  ·  F5 to stop",
    };
    let badge = starstrata::render::hud::overlay_badge(label.to_string(), win_w, below);
    snapshot.ui.push(badge);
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
        .map(Rich::from)
        .collect();
    snapshot.ui.push(UiElement::TextBlock {
        anchor: Anchor::TopLeft,
        x: 10,
        y: 10,
        lines,
        size: TEXT_SIZE,
    });
}

/// The inventory tab, and the panel while it is open (under any screen).
fn push_inventory(
    snapshot: &mut RenderSnapshot,
    engine: &GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &UiState,
) {
    let cursor = handler
        .cursor
        .map(|(x, y)| window_to_fb(handler, backend, x as i32, y as i32));
    let mut drawn = ui.inventory.elements(engine, backend, cursor);
    words(engine, ui).tag_all(&mut drawn);
    snapshot.ui.extend(drawn);
}

/// What finds the words that matter in a line.
pub(super) fn words<'a>(engine: &GameEngine, ui: &'a UiState) -> &'a Lexicon {
    ui.words.get_or_init(|| Lexicon::new(engine.defs()))
}

/// Every open screen, in drawing order.
fn push_screens(
    snapshot: &mut RenderSnapshot,
    engine: &GameEngine,
    backend: &mut RenderBackend,
    ui: &UiState,
) {
    for screen in ui.screens.iter() {
        if let Some(under) = screen.underlay() {
            snapshot.ui.insert(0, under);
        }
        let mut drawn = screen.elements(engine, backend);
        if screen.names_things() {
            words(engine, ui).tag_all(&mut drawn);
        }
        snapshot.ui.extend(drawn);
    }
}

/// Refresh the hovered tile's look when the cursor moved to another tile or
/// the game ticked. Nothing is hovered while a screen is open, nor under
/// the inventory panel, its tab or the speed buttons.
fn update_hover(
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &mut UiState,
) {
    let hovered = handler
        .cursor
        .filter(|_| !ui.screens.any_open())
        .filter(|&(x, y)| {
            let fb = window_to_fb(handler, backend, x as i32, y as i32);
            !ui.inventory.popup_open() && layers::at(fb, engine, backend, ui).is_none()
        })
        .and_then(|cursor| tile_at_cursor(handler, backend, cursor))
        .filter(|&tile| ui.sees(tile));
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

/// The crosshair, over everything, with a gun in the active hand and the
/// cursor on the world; it takes the cursor's place.
fn push_crosshair(
    snapshot: &mut RenderSnapshot,
    engine: &GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &mut UiState,
) {
    ui.aiming = false;
    if ui.screens.any_open() || engine.piloting().is_some() {
        return;
    }
    let held = engine.player().and_then(|p| engine.stance_of(p));
    let (Some(held), Some(at), Some((x, y))) = (held, engine.player_position(), handler.cursor)
    else {
        return;
    };
    let aim = window_to_fb(handler, backend, x as i32, y as i32);
    if ui.inventory.popup_open() || layers::at(aim, engine, backend, ui).is_some() {
        return;
    }
    let Some(cam) = camera(backend) else {
        return;
    };
    let from = cam.world_to_screen(f32::from(at.x) + 0.5, f32::from(at.y) + 0.5);
    ui.aiming = true;
    let cross = starstrata::render::mouse::crosshair::crosshair(&held, aim, from);
    snapshot.ui.extend(cross);
}

/// The hovered tile's outline (not while aiming), and its description in the
/// bottom-right; of the `rock` pointed at in mining mode, what it holds.
fn push_hover(
    snapshot: &mut RenderSnapshot,
    engine: &GameEngine,
    backend: &RenderBackend,
    (ui, rock): (&UiState, Option<Position>),
) {
    let lines = match (rock, &ui.hover) {
        (Some(at), _) => engine.rock_lines(at),
        (None, Some((_, _, look))) => {
            if !ui.aiming {
                let outline = starstrata::render::mouse::outline_element(look.x, look.y);
                snapshot.ui.insert(0, outline);
            }
            starstrata::render::mouse::tooltip_lines(
                look,
                ui.view.debug_overlay,
                !snapshot.lighting_enabled,
            )
        }
        (None, None) => return,
    };
    // Over the free camera's bar, if it shows.
    let bottom = super::rts_bar::top(engine, backend, ui).unwrap_or(backend.height());
    // Over the log's bar, or beside the log when it is open.
    let log = super::activity_panel::rect(engine, backend, ui);
    let (right, bottom) = match ui.activity.open {
        true => (log.x.max(0) as u32, bottom),
        false => (backend.width(), bottom.min(log.y.max(0) as u32)),
    };
    let mut tip = [starstrata::render::mouse::tooltip_element(
        lines, right, bottom,
    )];
    words(engine, ui).tag_all(&mut tip);
    snapshot.ui.extend(tip);
}

/// The transient message, centred near the bottom (above the action bar or
/// the free camera's bar while one shows).
fn push_message(
    snapshot: &mut RenderSnapshot,
    engine: &GameEngine,
    backend: &RenderBackend,
    ui: &mut UiState,
) {
    let bar = super::rts_bar::top(engine, backend, ui);
    let Some(text) = ui.current_message().map(Rich::from) else {
        return;
    };
    let text = words(engine, ui).tag(&text);
    // Anchor::Center puts the block's middle at (x, y): keep y well above
    // the bottom edge or half the text is drawn off-screen.
    let win = (backend.width(), backend.height());
    let y = if engine.piloting().is_some() {
        starstrata::render::ui::console::helm::keys_top(win, engine.mining_switch() == Some(true))
            .saturating_sub(36)
    } else if snapshot.player_action.is_some() {
        starstrata::render::ui::action_bar_top(backend.height()).saturating_sub(64)
    } else {
        bar.unwrap_or(backend.height()).saturating_sub(48)
    };
    snapshot.ui.push(UiElement::TextBlock {
        anchor: Anchor::Center,
        x: (backend.width() / 2) as i32,
        y,
        lines: vec![text],
        size: TEXT_SIZE,
    });
}

/// How long a frame may wait for input while a grid moves (about 60
/// frames/s), so frames between ticks can draw it gliding.
pub(super) const FRAME_INTERVAL: Duration = Duration::from_millis(16);
