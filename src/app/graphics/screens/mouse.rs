//! The mouse's screens: the right-click menu and the look window.

use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::mouse::{
    apply_choice, outline_element, ContextMenu, LookScreen, MenuEffect,
};
use starstrata::render::ui::UiElement;
use starstrata::render::{RenderBackend, StarstrataInput};

use super::super::click::apply_click;
use super::super::glue::{fit_on_screen, menu_hit, player_at};
use super::{Cx, Outcome, Screen};

impl Screen for ContextMenu {
    fn elements(&self, _engine: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement> {
        vec![fit_on_screen(backend, self.element())]
    }

    /// The outline of the tile it is about.
    fn underlay(&self) -> Option<UiElement> {
        Some(outline_element(self.look.x, self.look.y))
    }

    fn selected(&mut self) -> Option<&mut usize> {
        Some(&mut self.menu.selected)
    }

    /// A click on a row picks it, a click outside closes it.
    fn handle(
        &mut self,
        input: StarstrataInput,
        click: Option<(f32, f32)>,
        cx: &mut Cx,
    ) -> Outcome {
        let effect = match click {
            Some((fx, fy)) => {
                let element = fit_on_screen(cx.backend, self.element());
                match menu_hit(cx.backend, &element, fx, fy) {
                    MenuHit::Outside | MenuHit::Close => MenuEffect::Close,
                    MenuHit::Panel => MenuEffect::None,
                    MenuHit::Row(row) => self.click(Some(row)),
                }
            }
            None => ContextMenu::handle(self, input),
        };
        match effect {
            MenuEffect::None => Outcome::Stay,
            MenuEffect::Close => Outcome::Close,
            MenuEffect::Choose(choice) => {
                // Closes first: the choice may open another screen.
                if let Some(player) = player_at(cx.engine) {
                    let effect = apply_choice(&choice, &self.look, player);
                    apply_click(effect, cx.engine, (self.look.x, self.look.y), cx.ui);
                }
                Outcome::Close
            }
        }
    }
}

impl Screen for LookScreen {
    fn elements(&self, _engine: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement> {
        vec![self.element(backend.width(), backend.height())]
    }

    /// Nothing to select.
    fn selected(&mut self) -> Option<&mut usize> {
        None
    }

    /// Any click closes it.
    fn handle(
        &mut self,
        input: StarstrataInput,
        click: Option<(f32, f32)>,
        _cx: &mut Cx,
    ) -> Outcome {
        if click.is_some() || LookScreen::handle(self, input) == MenuEffect::Close {
            Outcome::Close
        } else {
            Outcome::Stay
        }
    }
}
