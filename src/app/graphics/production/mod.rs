//! The production window ([`starstrata::render::ui::production_sheet`]) as a
//! screen, and its tab with someone possessed. The comma key, the tab or the
//! free camera bar's button open it, possessed or not. A click on a machine
//! opens that machine's own window in its place, and with nobody possessed
//! points the view at it. The game goes on behind it.

use starstrata::game::world::Position;
use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::ui::{
    production_last, production_sheet, production_tab_elements, production_tab_rect, ProductionHit,
    UiElement,
};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::glue::{look_at, window_to_fb};
use super::screens::{Cx, FabricatorScreen, MachineScreen, Outcome, Screen};
use super::state::UiState;
use crate::app::winit_input::WinitInputHandler;

#[derive(Default)]
pub(super) struct ProductionScreen {
    /// The first line shown.
    first: usize,
    cursor: Option<(i32, i32)>,
}

fn win(backend: &RenderBackend) -> (u32, u32) {
    (backend.width(), backend.height())
}

/// Open the window of the machine at `at`, the view on it with nobody
/// possessed.
fn go_to(at: Position, cx: &mut Cx) {
    if cx.engine.player().is_none() {
        look_at(at, cx.engine, cx.backend);
    }
    if cx.engine.is_players_fabricator(at) {
        let screen = FabricatorScreen::open(cx.engine, at, &cx.ui.last_made);
        cx.ui.screens.open(screen);
    } else {
        cx.ui.screens.open(MachineScreen::open(cx.engine, at));
    }
}

impl Screen for ProductionScreen {
    fn elements(&self, engine: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement> {
        let all = engine.production();
        production_sheet(&all, self.first, win(backend), self.cursor).ui
    }

    fn selected(&mut self) -> Option<&mut usize> {
        None
    }

    fn hit(&self, at: (f32, f32), engine: &GameEngine, backend: &mut RenderBackend) -> MenuHit {
        let sheet = production_sheet(&engine.production(), self.first, win(backend), None);
        match sheet.at((at.0 as i32, at.1 as i32)) {
            None => MenuHit::Outside,
            Some(ProductionHit::Close) => MenuHit::Close,
            Some(_) => MenuHit::Panel,
        }
    }

    fn point(&mut self, at: (f32, f32), _: &GameEngine, _: &mut RenderBackend) {
        self.cursor = Some((at.0 as i32, at.1 as i32));
    }

    fn handle(
        &mut self,
        input: StarstrataInput,
        click: Option<(f32, f32)>,
        cx: &mut Cx,
    ) -> Outcome {
        use StarstrataInput as I;
        let all = cx.engine.production();
        let win = win(cx.backend);
        if let Some(at) = click {
            let sheet = production_sheet(&all, self.first, win, None);
            return match sheet.at((at.0 as i32, at.1 as i32)) {
                Some(ProductionHit::Machine(at)) => {
                    go_to(at, cx);
                    Outcome::Close
                }
                Some(ProductionHit::Panel) => Outcome::Stay,
                Some(ProductionHit::Close) | None => Outcome::Close,
            };
        }
        let last = production_last(&all, win.1);
        match input {
            I::Back | I::Interact | I::ToggleProduction => return Outcome::Close,
            I::Down | I::FaceDown => self.first = (self.first + 1).min(last),
            I::Up | I::FaceUp => self.first = self.first.min(last).saturating_sub(1),
            _ => {}
        }
        Outcome::Stay
    }

    fn releases_held_on_close(&self) -> bool {
        true
    }
}

/// Whether the tab shows: with someone possessed, but not at a helm.
fn has_tab(engine: &GameEngine) -> bool {
    engine.player().is_some() && engine.piloting().is_none()
}

/// The tab, with someone possessed.
pub(super) fn tab(
    engine: &GameEngine,
    backend: &RenderBackend,
    handler: &WinitInputHandler,
    ui: &UiState,
) -> Vec<UiElement> {
    if !has_tab(engine) {
        return Vec::new();
    }
    let cursor = handler.cursor.filter(|_| !ui.screens.any_open());
    let on = cursor.is_some_and(|(x, y)| {
        covers(
            window_to_fb(handler, backend, x as i32, y as i32),
            engine,
            backend,
        )
    });
    production_tab_elements(win(backend), on)
}

/// Whether framebuffer pixel `fb` is on the tab.
pub(super) fn covers(fb: (f32, f32), engine: &GameEngine, backend: &RenderBackend) -> bool {
    has_tab(engine) && production_tab_rect(win(backend)).contains(fb.0 as i32, fb.1 as i32)
}

/// A click on the tab: the left button opens the window.
pub(super) fn click(input: StarstrataInput, ui: &mut UiState) -> bool {
    if matches!(input, StarstrataInput::MouseLeft { .. }) {
        ui.screens.push(ProductionScreen::default());
    }
    true
}

#[cfg(test)]
mod tests;
