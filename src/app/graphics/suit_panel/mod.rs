//! The suit panel ([`starstrata::render::ui::suit`]): there while the
//! possessed person wears a helmet that seals, except at a helm, whose
//! display has its place. Its switches are clicked; the thrusters' also has
//! the key on it.

use std::collections::VecDeque;

use starstrata::game::view::{ModuleState, SuitModule, SuitTank, SuitView};
use starstrata::game::GameEngine;
use starstrata::render::ui::suit::{self, AirUse};
use starstrata::render::ui::UiElement;
use starstrata::render::{RenderBackend, StarstrataInput};

use super::glue::window_to_fb;
use super::state::UiState;
use super::tick_cache::TickCache;
use crate::app::winit_input::WinitInputHandler;

/// Over how many ticks the use of air is measured: a second.
const MEASURED: u64 = 10;
const TICKS_A_MINUTE: u64 = 600;

/// What the panel shows, found once a tick.
#[derive(Debug, Default)]
pub(super) struct SuitPanel {
    view: TickCache<Option<SuitView>>,
    /// The tank at the last ticks, the oldest first.
    tank: VecDeque<(u64, SuitTank)>,
}

impl SuitPanel {
    fn refresh(&mut self, engine: &GameEngine) {
        let now = engine.tick_count();
        self.view.refresh(now, 1, || engine.suit_view());
        let tank = self.view.get().as_ref().and_then(|v| v.tank);
        let Some(tank) = tank else {
            self.tank.clear();
            return;
        };
        // Another tank, one being filled, or another game: from the start.
        let last = self.tank.back().copied();
        let follows =
            |(at, was): (u64, SuitTank)| was.item == tank.item && was.gas >= tank.gas && at <= now;
        if !last.is_none_or(follows) {
            self.tank.clear();
        }
        if last.is_none_or(|(at, _)| at != now) || self.tank.is_empty() {
            self.tank.push_back((now, tank));
        }
        while self.tank.front().is_some_and(|(at, _)| at + MEASURED < now) {
            self.tank.pop_front();
        }
    }

    /// How fast the tank empties, over the last second.
    fn air_use(&self) -> AirUse {
        let (Some(&(from, was)), Some(&(to, is))) = (self.tank.front(), self.tank.back()) else {
            return AirUse::default();
        };
        let (used, ticks) = (was.gas - is.gas, to - from);
        if used == 0 || ticks == 0 {
            return AirUse::default();
        }
        let a_minute = used * TICKS_A_MINUTE / ticks;
        AirUse {
            per_minute: (a_minute * 1000 / is.capacity.max(1)) as u32,
            lasts: Some((is.gas * 60 / a_minute.max(1)) as u32),
        }
    }
}

fn win(backend: &RenderBackend) -> (u32, u32) {
    (backend.width(), backend.height())
}

/// The panel, with a suit helmet on.
pub(super) fn elements(
    engine: &GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &mut UiState,
) -> Vec<UiElement> {
    if engine.player().is_none() || engine.piloting().is_some() {
        ui.suit = SuitPanel::default();
        return Vec::new();
    }
    ui.suit.refresh(engine);
    let cursor = handler.cursor.filter(|_| !ui.screens.any_open());
    let cursor = cursor.map(|(x, y)| {
        let (x, y) = window_to_fb(handler, backend, x as i32, y as i32);
        (x as i32, y as i32)
    });
    let view = ui.suit.view.get().as_ref();
    view.map_or(Vec::new(), |v| {
        suit::elements(v, ui.suit.air_use(), win(backend), cursor)
    })
}

/// Whether framebuffer pixel `fb` is on the panel.
pub(super) fn covers(fb: (f32, f32), backend: &RenderBackend, ui: &UiState) -> bool {
    let at = (fb.0 as i32, fb.1 as i32);
    let view = ui.suit.view.get().as_ref();
    view.is_some_and(|v| suit::covers(v, win(backend), at))
}

/// Take a click on the panel; the left button works its switches.
pub(super) fn click(
    input: StarstrataInput,
    fb: (f32, f32),
    engine: &mut GameEngine,
    backend: &RenderBackend,
    ui: &mut UiState,
) -> bool {
    let at = (fb.0 as i32, fb.1 as i32);
    let Some(view) = ui.suit.view.get() else {
        return false;
    };
    let module = suit::module_at(view, win(backend), at)
        .filter(|_| matches!(input, StarstrataInput::MouseLeft { .. }));
    let Some(module) = module else {
        return true;
    };
    match (module, view.module(module)) {
        (SuitModule::Visor, _) => {
            let command = engine.visor_toggle();
            engine.enqueue(command);
            ui.suit.view.forget();
        }
        (SuitModule::Rcs, ModuleState::NotFitted) => ui.say("The suit is not sealed"),
        // The game says why, where it can't be.
        (SuitModule::Rcs, _) => {
            let command = engine.suit_rcs_toggle();
            engine.enqueue(command);
            ui.suit.view.forget();
        }
        (SuitModule::Jetpack, _) => ui.say("No jetpack fitted"),
        (SuitModule::CombatHud, _) => ui.say("This suit is no combat armor"),
    }
    true
}

#[cfg(test)]
mod tests;
