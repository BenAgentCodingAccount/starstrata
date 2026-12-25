//! The keyboard menus as screens: pick-up and helm. A
//! click on one is the key it stands for ([`super::as_key`]).

use starstrata::game::GameEngine;
use starstrata::render::ui::{pick_up_screen_still_needed, PickUpEffect, PickUpScreen, UiElement};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::{as_key, Cx, Outcome, Screen};

impl Screen for PickUpScreen {
    fn elements(&self, engine: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement> {
        PickUpScreen::elements(
            self,
            &engine.ground_items(),
            backend.width(),
            backend.height(),
        )
    }

    fn selected(&mut self) -> Option<&mut usize> {
        Some(match &mut self.prompt {
            Some((_, prompt)) => &mut prompt.selected,
            None => &mut self.menu.selected,
        })
    }

    fn handle(
        &mut self,
        input: StarstrataInput,
        click: Option<(f32, f32)>,
        cx: &mut Cx,
    ) -> Outcome {
        let Some(input) = as_key(self, input, click, cx) else {
            return Outcome::Stay;
        };
        match PickUpScreen::handle(self, input, &cx.engine.ground_items()) {
            PickUpEffect::None => {}
            PickUpEffect::Close => return Outcome::Close,
            PickUpEffect::Enqueue(cmd) => cx.engine.enqueue(cmd),
            PickUpEffect::Message(text) => cx.ui.say(text),
        }
        Outcome::Stay
    }

    fn blocks_held_zoom(&self) -> bool {
        true
    }

    fn releases_held_on_close(&self) -> bool {
        true
    }

    /// A failed pick-up (a full inventory) leaves the items, so it stays
    /// open until none are left under the player.
    fn stale(&self, engine: &GameEngine) -> bool {
        !pick_up_screen_still_needed(&engine.ground_items())
    }
}
