//! Taking and letting go of people (Tab, or a double click on someone), and
//! what input does while nobody is possessed.

use std::time::{Duration, Instant};

use bevy_ecs::entity::Entity;
use starstrata::game::medical::Stage;
use starstrata::game::world::PersistId;
use starstrata::game::GameEngine;
use starstrata::render::mouse::{LookScreen, OrderMenu};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::glue::{camera, tile_under, window_to_fb};
use super::screens::MaterialScreen;
use super::selection;
use super::state::UiState;
use super::system_map::SystemMapScreen;
use super::time_control::TimeControl;
use crate::app::winit_input::WinitInputHandler;

/// Two clicks on the same person this close together are a double click.
pub(super) const DOUBLE_CLICK: Duration = Duration::from_millis(400);

/// What to do about having nobody.
const HOW_TO_POSSESS: &str = "Double-click someone to possess them";

/// What the window remembers about possession. Never saved.
#[derive(Default)]
pub(super) struct Possession {
    /// Who was possessed last, by `PersistId`: Tab goes back to them.
    last: Option<u64>,
    /// Who the last click was on, and when.
    click: Option<(u64, Instant)>,
}

impl Possession {
    /// A click on person `id` at `now`: whether it makes a double click.
    pub(super) fn clicked(&mut self, id: u64, now: Instant) -> bool {
        let double = self
            .click
            .is_some_and(|(who, when)| who == id && now.duration_since(when) <= DOUBLE_CLICK);
        self.click = (!double).then_some((id, now));
        double
    }
}

/// Tab: let go of whoever is possessed, or go back to who was last.
pub(super) fn toggle(engine: &mut GameEngine, ui: &mut UiState) {
    if let Some(who) = engine.player() {
        ui.possession.last = engine.ecs.get::<PersistId>(who).map(|id| id.0);
        engine.release_player();
        forget_body(ui);
        ui.say("Free camera");
        return;
    }
    // From a ship flown to the one it is flown through.
    if let Some(who) = engine.pilot() {
        return possess(who, engine, ui);
    }
    match ui.possession.last.and_then(|id| engine.body_by_id(id)) {
        Some(who) => possess(who, engine, ui),
        None => ui.say(HOW_TO_POSSESS),
    }
}

/// Possess `who`, unless they are dead.
pub(super) fn possess(who: Entity, engine: &mut GameEngine, ui: &mut UiState) {
    let health = engine.health_of(who);
    if health.is_some_and(|h| h.stage == Stage::Dead) {
        ui.say("They are dead");
        return;
    }
    engine.set_player(who);
    forget_body(ui);
    ui.say(format!("Possessing: {}", engine.person_name(who)));
}

/// The possessed person died: the view goes free where they fell, and what
/// was open on their behalf closes. Tab has nobody to go back to.
pub(super) fn lost(engine: &mut GameEngine, ui: &mut UiState) {
    let Some(who) = engine.player() else {
        return;
    };
    let name = engine.person_name(who);
    engine.release_player();
    ui.screens.clear();
    ui.possession.last = None;
    forget_body(ui);
    ui.say(format!("{name} died"));
}

/// Forget what the window keeps about the body the player had.
fn forget_body(ui: &mut UiState) {
    ui.inventory.collapse();
    ui.inventory.screen.open.opened.clear();
    ui.helm_sent = None;
    ui.hover = None;
    ui.possession.click = None;
}

/// Whether `input` does the same with nobody possessed: time, the view and
/// the menus.
pub(super) fn needs_nobody(input: StarstrataInput) -> bool {
    use StarstrataInput as I;
    match input {
        I::Back
        | I::TogglePause
        | I::TogglePossession
        | I::ZoomIn
        | I::ZoomOut
        | I::ToggleDebugOverlay
        | I::TogglePathDebug
        | I::CycleAtmosOverlay
        | I::ToggleLighting
        | I::ToggleSubfloorView
        | I::DebugSpawnRaiders
        | I::DebugStartFire
        | I::DebugRaidShip
        | I::ToggleSkills
        | I::ToggleProduction => true,
        I::SlotKey(n) => TimeControl::of_key(n).is_some(),
        _ => false,
    }
}

/// Act on `input` with nobody possessed: a click or a drag selects
/// ([`selection`]), a double click possesses, a right click sends the selected
/// to open floor or gives them orders for anything else ([`send`]; with nobody
/// selected it looks), the climb keys change the level
/// in view, and `[` and `]` the grid. B opens the build palette; with a build tool in hand, a press
/// plans with it (`build_mode.rs`); with things to be carried, it says where
/// to (`picks.rs`). R opens the resource menu. The held keys pan (`held.rs`). Anything else needs a body, and
/// says so.
pub(super) fn handle_free_input(
    input: StarstrataInput,
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &mut UiState,
) {
    use StarstrataInput as I;
    match input {
        I::MouseLeft { x, y } if ui.build.active() => {
            let fb = window_to_fb(handler, backend, x, y);
            super::build_mode::press(fb, engine, backend, ui);
        }
        I::MouseLeft { x, y } if ui.picks.is_carrying() => {
            let (fx, fy) = window_to_fb(handler, backend, x, y);
            let point = camera(backend).map(|cam| cam.screen_to_world(fx, fy));
            let at = point
                .and_then(|(x, y)| engine.tile_at_point(selection::units(x), selection::units(y)));
            super::picks::carry_to(at, handler.modifiers.shift_key(), engine, ui);
        }
        I::Build => {
            let palette = super::build_palette::BuildPalette::open(engine, ui.build.color)
                .choosing(&ui.build.makes);
            ui.screens.push(palette);
        }
        I::MouseLeft { x, y } => {
            let (fx, fy) = window_to_fb(handler, backend, x, y);
            let Some(at) = camera(backend).map(|cam| cam.screen_to_world(fx, fy)) else {
                return;
            };
            let shift = handler.modifiers.shift_key();
            if !double_click(at, shift, engine, ui) {
                selection::press((x, y), at, engine, backend, handler, ui);
            }
        }
        I::MouseRight { x, y } => {
            let (fx, fy) = window_to_fb(handler, backend, x, y);
            if !ui.selection.ids().is_empty() {
                let keys = handler.modifiers;
                let moved =
                    !keys.alt_key() && send((fx, fy), keys.shift_key(), engine, backend, ui);
                if !moved {
                    open_orders((fx, fy), engine, backend, ui);
                }
                return;
            }
            let point = camera(backend).map(|cam| cam.screen_to_world(fx, fy));
            let plan = point.and_then(|(x, y)| {
                let at = engine.tile_at_point(selection::units(x), selection::units(y))?;
                MaterialScreen::change(engine, at, Some((fx, fy)))
            });
            if plan.is_some() {
                ui.screens.open(plan);
                return;
            }
            let look = tile_under(backend, fx, fy).and_then(|(tx, ty)| engine.look_at(tx, ty));
            if let Some(look) = look {
                ui.screens.push(LookScreen::detailed(&look));
            }
        }
        I::Free(key) => super::shortcuts::press(key, engine, backend, handler, ui),
        // Nobody to lie down: the key is free, for what is being built or
        // else the resource menu.
        I::Rest if ui.build.active() => super::build_mode::turn(engine, backend, handler, ui),
        // There is no gun to load: the key shapes the wall in hand.
        I::Reload if ui.build.active() => {
            if !super::shape_bar::next(engine, ui) {
                ui.say("That comes in one shape");
            }
        }
        I::Rest => ui.resources.toggle_menu(),
        I::ItemMenu => ui.screens.push(SystemMapScreen::open(engine, false)),
        I::ClimbUp => {
            if !engine.look_at_next_level(true) {
                ui.say("No level above");
            }
        }
        I::ClimbDown => {
            if !engine.look_at_next_level(false) {
                ui.say("No level below");
            }
        }
        // Another grid in view: the camera starts over on its middle.
        I::LookAtGrid { forward } => {
            if engine.look_at_next_grid(forward) {
                super::glue::start_camera(backend, engine);
            } else {
                ui.say("No other grid");
            }
        }
        I::Up
        | I::Down
        | I::Left
        | I::Right
        | I::FaceUp
        | I::FaceDown
        | I::FaceLeft
        | I::FaceRight
        | I::PanUp
        | I::PanDown
        | I::PanLeft
        | I::PanRight
        | I::Skip
        | I::Confirm
        | I::TextChar(_)
        | I::TextBackspace => {}
        _ => ui.say(HOW_TO_POSSESS),
    }
}

/// Send the selected to framebuffer pixel `fb`, after what they do with
/// `append`; the armed of them after the enemy there, if one is. Returns whether there is open floor there with nobody on it: a
/// machine, a thing or a person gets the menu instead, as anything does
/// with Alt.
fn send(
    fb: (f32, f32),
    append: bool,
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    ui: &mut UiState,
) -> bool {
    let Some(point) = camera(backend).map(|cam| cam.screen_to_world(fb.0, fb.1)) else {
        return false;
    };
    let under = selection::person_under(engine, point).map(|p| p.id);
    if let Some(foe) = under.filter(|&id| engine.is_enemy(id)) {
        let selected = ui.selection.people(engine);
        // With no guns among them, the menu says so.
        return engine.order_attack(&selected, foe, append) > 0;
    }
    let at = engine.tile_at_point(selection::units(point.0), selection::units(point.1));
    let open = at.filter(|&at| engine.order_tile(at).is_some_and(|t| t.open_floor));
    let Some(at) = open.filter(|_| under.is_none()) else {
        return false;
    };
    let selected = ui.selection.people(engine);
    if engine.order_move(&selected, at, append) == 0 {
        ui.say(super::screens::NO_WAY);
    }
    true
}

/// Open the menu of orders the selected can be given for the tile at
/// framebuffer pixel `(fx, fy)`, on any grid in view.
fn open_orders(
    (fx, fy): (f32, f32),
    engine: &GameEngine,
    backend: &mut RenderBackend,
    ui: &mut UiState,
) {
    let Some(point) = camera(backend).map(|cam| cam.screen_to_world(fx, fy)) else {
        return;
    };
    let Some(at) = engine.tile_at_point(selection::units(point.0), selection::units(point.1))
    else {
        return;
    };
    let outline = tile_under(backend, fx, fy);
    let selected = ui.selection.people(engine);
    if let Some(menu) = OrderMenu::open(engine, &selected, at, (fx as i32, fy as i32), outline) {
        let see = engine.can_look_under(at, ui.sees_under_floors());
        let rule = engine.wire_rule(at).is_some();
        ui.screens.push(
            menu.with_under_floor(see)
                .with_wire_rule(rule)
                .with_patients(engine.patients_at(at)),
        );
    }
}

/// A press at `at` (tiles of the view grid): possess who is there if it makes
/// a double click. Returns whether it did. With Shift, clicks only select.
fn double_click(at: (f32, f32), shift: bool, engine: &mut GameEngine, ui: &mut UiState) -> bool {
    let Some(person) = selection::person_under(engine, at).filter(|_| !shift) else {
        ui.possession.click = None;
        return false;
    };
    let double = ui.possession.clicked(person.id, Instant::now());
    if double {
        possess(person.who, engine, ui);
    }
    double
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_two_quick_clicks_on_one_person_are_a_double_click() {
        let mut p = Possession::default();
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        assert!(!p.clicked(1, at(0)));
        assert!(!p.clicked(2, at(100)), "someone else");
        assert!(!p.clicked(2, at(700)), "too late");
        assert!(p.clicked(2, at(900)));
        assert!(!p.clicked(2, at(1000)), "a third click starts over");
    }

    #[test]
    fn tab_lets_go_and_goes_back() {
        let mut engine = GameEngine::new_demo_scene();
        let mut ui = UiState::default();
        let who = engine.player();
        ui.inventory.expanded = true;
        toggle(&mut engine, &mut ui);
        assert_eq!(engine.player(), None);
        assert!(!ui.inventory.expanded, "the inventory was theirs");
        toggle(&mut engine, &mut ui);
        assert_eq!(engine.player(), who);
    }

    #[test]
    fn tab_with_nobody_before_possesses_nobody() {
        let mut engine = GameEngine::new_demo_scene();
        engine.release_player();
        let mut ui = UiState::default();
        toggle(&mut engine, &mut ui);
        assert_eq!(engine.player(), None);
        assert_eq!(ui.current_message(), Some(HOW_TO_POSSESS));
    }
}
