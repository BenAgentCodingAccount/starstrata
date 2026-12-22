//! The keyboard menus as screens: pick-up, build and helm. A
//! click on one is the key it stands for ([`super::as_key`]).

use starstrata::game::blueprint::designate::Plan;
use starstrata::game::facing;
use starstrata::game::GameEngine;
use starstrata::render::ui::{
    build_hint, pick_up_screen_still_needed, BuildEffect, BuildScreen, HelmEffect, HelmScreen,
    PickUpEffect, PickUpScreen, UiElement,
};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::{as_key, Cx, Outcome, Screen};
use crate::app::graphics::system_map::SystemMapScreen;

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

/// R in the build screen: turn what is picked, if it has a front.
fn turn(screen: &mut BuildScreen, cx: &mut Cx) {
    let engine: &GameEngine = cx.engine;
    let faces = |turned| engine.faced_plan(screen.action()?, turned)?.facing;
    match faces(screen.turned()).zip(faces(None)) {
        Some((shown, by_itself)) => screen.turn(facing::next(shown, by_itself)),
        None => cx.ui.say("That has no front to turn"),
    }
}

impl Screen for BuildScreen {
    /// What is picked, on the tile in front, if it builds something.
    fn plan(&self, engine: &GameEngine) -> Option<Plan> {
        let action = self.action().filter(|a| a.is_build())?;
        engine.faced_plan(action, self.turned())
    }

    fn beside_them(&self) -> bool {
        true
    }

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
        if input == StarstrataInput::Rest {
            turn(self, cx);
            return Outcome::Stay;
        }
        match BuildScreen::handle(self, input) {
            BuildEffect::None => {}
            BuildEffect::Close => return Outcome::Close,
            BuildEffect::Enqueue(_) if self.plan(cx.engine).is_some_and(|p| !p.stands) => {
                cx.ui.say("Its back must be against a hull wall");
            }
            BuildEffect::Enqueue(cmd) => {
                let blocked = self.plan(cx.engine).is_some_and(|p| p.front_blocked);
                cx.engine.enqueue(cmd);
                if blocked {
                    cx.ui
                        .say("Front is blocked: turn it (R) or clear the way to use it");
                } else if let Some(hint) = build_hint(&cmd) {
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
            HelmEffect::None => {}
            HelmEffect::Close => return Outcome::Close,
            HelmEffect::Enqueue(cmd) => {
                cx.engine.enqueue(cmd);
                return Outcome::Close;
            }
            HelmEffect::PickDestination => {
                let map = SystemMapScreen::open(cx.engine, true);
                cx.ui.screens.push(map);
                return Outcome::Close;
            }
            HelmEffect::Message(text) => cx.ui.say(text),
        }
        Outcome::Stay
    }

    /// It closes once the player is no longer at the helm.
    fn stale(&self, engine: &GameEngine) -> bool {
        engine.piloting().is_none()
    }
}
