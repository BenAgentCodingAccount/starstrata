//! The mouse's screens: the right-click menu and the look window.

use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::mouse::{
    apply_choice, outline_element, ClickEffect, ContextMenu, LookScreen, MenuEffect,
};
use starstrata::render::ui::UiElement;
use starstrata::render::{RenderBackend, StarstrataInput};

use super::super::click::apply_click;
use super::super::glue::player_at;
use super::{Cx, Outcome, Screen};

impl Screen for ContextMenu {
    fn elements(&self, _engine: &GameEngine, _backend: &mut RenderBackend) -> Vec<UiElement> {
        vec![self.element()]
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
            Some(at) => match self.hit(at, cx.engine, cx.backend) {
                MenuHit::Outside | MenuHit::Close => MenuEffect::Close,
                MenuHit::Panel => MenuEffect::None,
                MenuHit::Page(row) => {
                    self.menu.selected = row;
                    MenuEffect::None
                }
                MenuHit::Row(row) => self.click(Some(row)),
            },
            None => ContextMenu::handle(self, input),
        };
        match effect {
            MenuEffect::None => Outcome::Stay,
            MenuEffect::Close => Outcome::Close,
            MenuEffect::Choose(choice) => {
                // Closes first: the choice may open another screen.
                let Some(player) = player_at(cx.engine) else {
                    return Outcome::Close;
                };
                let effect = apply_choice(&choice, &self.look, player);
                let refused = matches!(
                    effect,
                    ClickEffect::Enqueue {
                        message: Some(_),
                        ..
                    }
                );
                apply_click(effect, cx.engine, (self.look.x, self.look.y), cx.ui);
                if !refused && self.stays_after(&choice) {
                    return Outcome::Stay;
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
