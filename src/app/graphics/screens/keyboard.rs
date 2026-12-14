//! The keyboard menus as screens: pick-up, inventory, build and helm. A
//! click on one is the key it stands for ([`super::as_key`]).

use starstrata::game::GameEngine;
use starstrata::render::snapshot::inventory_rows;
use starstrata::render::ui::{
    build_hint, pick_up_screen_still_needed, BuildEffect, BuildScreen, HelmScreen, InventoryScreen,
    PickUpEffect, PickUpScreen, ScreenEffect, UiElement,
};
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

impl Screen for InventoryScreen {
    fn elements(&self, engine: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement> {
        InventoryScreen::elements(
            self,
            &inventory_rows(engine),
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
        match InventoryScreen::handle(self, input, &inventory_rows(cx.engine)) {
            ScreenEffect::None => {}
            ScreenEffect::Close => return Outcome::Close,
            // The screen stays open after a drop; its selection is clamped
            // to the shrunk inventory on the next input.
            ScreenEffect::Enqueue(cmd) => cx.engine.enqueue(cmd),
        }
        Outcome::Stay
    }

    fn blocks_held_zoom(&self) -> bool {
        true
    }

    fn releases_held_on_close(&self) -> bool {
        true
    }
}

impl Screen for BuildScreen {
    fn elements(&self, _engine: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement> {
        BuildScreen::elements(self, backend.width(), backend.height())
    }

    fn selected(&mut self) -> Option<&mut usize> {
        Some(&mut self.menu.selected)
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
        match BuildScreen::handle(self, input) {
            BuildEffect::None => {}
            BuildEffect::Close => return Outcome::Close,
            BuildEffect::Enqueue(cmd) => {
                cx.engine.enqueue(cmd);
                if let Some(hint) = build_hint(&cmd) {
                    cx.ui.say(hint);
                }
                return Outcome::Close;
            }
            BuildEffect::Message(text) => cx.ui.say(text),
        }
        Outcome::Stay
    }

    /// Its keys never reach the held set anyway.
    fn blocks_held_movement(&self) -> bool {
        false
    }

    fn releases_held_on_close(&self) -> bool {
        true
    }
}

impl Screen for HelmScreen {
    fn elements(&self, _engine: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement> {
        HelmScreen::elements(self, backend.width(), backend.height())
    }

    fn selected(&mut self) -> Option<&mut usize> {
        Some(&mut self.menu.selected)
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
        match HelmScreen::handle(self, input) {
            BuildEffect::None => {}
            BuildEffect::Close => return Outcome::Close,
            BuildEffect::Enqueue(cmd) => {
                cx.engine.enqueue(cmd);
                return Outcome::Close;
            }
            BuildEffect::Message(text) => cx.ui.say(text),
        }
        Outcome::Stay
    }

    /// It closes once the player is no longer at the helm.
    fn stale(&self, engine: &GameEngine) -> bool {
        engine.piloting().is_none()
    }
}
