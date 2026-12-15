//! The death screen in the window (`docs/design/medical.md`, decision 21):
//! it opens over the game when the player dies, pausing it, and offers a
//! save to load, a new game or quitting.

use starstrata::game::medical::Stage;
use starstrata::game::GameEngine;
use starstrata::render::ui::{DeathEffect, DeathScreen, UiElement};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::escape_input::{open_load, replace_game};
use super::screens::{as_key, Cx, Outcome, Screen};
use super::state::UiState;

/// Whether the player is dead.
fn player_dead(engine: &GameEngine) -> bool {
    engine
        .player()
        .and_then(|p| engine.health_of(p))
        .is_some_and(|h| h.stage == Stage::Dead)
}

/// Open the death screen when the player has died and it is not open yet.
pub(super) fn open_if_dead(engine: &GameEngine, ui: &mut UiState) {
    if player_dead(engine) && !ui.screens.game_over_open() {
        ui.screens.push(DeathScreen::default());
    }
}

impl Screen for DeathScreen {
    fn elements(&self, _engine: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement> {
        vec![self.element(backend.width(), backend.height())]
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
        match DeathScreen::handle(self, input) {
            DeathEffect::None => Outcome::Stay,
            DeathEffect::LoadSave => {
                open_load(cx.ui);
                Outcome::Stay
            }
            DeathEffect::NewGame => new_game(cx),
            DeathEffect::Quit => Outcome::Quit,
        }
    }

    fn pauses_game(&self) -> bool {
        true
    }

    fn blocks_held_zoom(&self) -> bool {
        true
    }

    fn stale(&self, engine: &GameEngine) -> bool {
        !player_dead(engine)
    }

    fn game_over(&self) -> bool {
        true
    }
}

/// Start a new game from the definitions on disk, as the launcher does.
fn new_game(cx: &mut Cx) -> Outcome {
    match crate::app::new_game_defs() {
        Ok(defs) => {
            let next = GameEngine::new_demo_scene_with_defs(defs);
            replace_game(next, cx.engine, cx.backend, cx.ui);
            cx.ui.say("New game".to_string());
            Outcome::Close
        }
        Err(e) => {
            cx.ui.say(format!("Could not start a new game: {e}"));
            Outcome::Stay
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::graphics::screens::handle_top;
    use crate::app::winit_input::WinitInputHandler;
    use starstrata::game::medical::DamageKind;
    use starstrata::game::world::PlayerCommand;
    use starstrata::render::terminal::TerminalRenderer;

    /// The demo with its player dead of poison.
    fn dead_player() -> GameEngine {
        let mut engine = GameEngine::new_demo_scene();
        engine.enqueue(PlayerCommand::DebugHurt {
            kind: DamageKind::Toxin,
            part: None,
            amount: 20_000,
        });
        engine.tick();
        assert!(player_dead(&engine));
        engine
    }

    #[test]
    fn it_opens_once_when_the_player_dies_and_pauses_the_game() {
        let mut ui = UiState::default();
        let alive = GameEngine::new_demo_scene();
        open_if_dead(&alive, &mut ui);
        assert!(!ui.screens.any_open());
        let dead = dead_player();
        open_if_dead(&dead, &mut ui);
        open_if_dead(&dead, &mut ui);
        assert_eq!(ui.screens.iter().count(), 1);
        assert!(ui.screens.game_over_open() && ui.screens.pauses_game());
    }

    #[test]
    fn new_game_replaces_the_dead_game_and_closes_it() {
        let mut ui = UiState::default();
        let mut engine = dead_player();
        open_if_dead(&engine, &mut ui);
        let mut backend = RenderBackend::new(Box::new(TerminalRenderer::new()));
        let mut handler = WinitInputHandler::default();
        let mut cx = Cx {
            engine: &mut engine,
            backend: &mut backend,
            handler: &mut handler,
            ui: &mut ui,
        };
        assert!(!handle_top(StarstrataInput::Down, None, &mut cx));
        assert!(!handle_top(StarstrataInput::Confirm, None, &mut cx));
        assert!(!player_dead(&engine));
        assert!(!ui.screens.any_open());
    }

    #[test]
    fn load_save_opens_the_load_list_above_it() {
        let mut ui = UiState::default();
        let mut engine = dead_player();
        open_if_dead(&engine, &mut ui);
        let mut backend = RenderBackend::new(Box::new(TerminalRenderer::new()));
        let mut handler = WinitInputHandler::default();
        let mut cx = Cx {
            engine: &mut engine,
            backend: &mut backend,
            handler: &mut handler,
            ui: &mut ui,
        };
        assert!(!handle_top(StarstrataInput::Confirm, None, &mut cx));
        assert_eq!(ui.screens.iter().count(), 2);
        assert!(!ui.screens.top().is_some_and(|s| s.game_over()));
    }
}
