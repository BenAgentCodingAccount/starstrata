//! Deaths in the window (`docs/design/medical.md`, decision 21): when the
//! possessed person dies the view goes to the free camera, to possess
//! someone else. Once nobody is left alive the death screen opens over the
//! game, pausing it, and offers a save to load, a new game or quitting.

use starstrata::game::medical::Stage;
use starstrata::game::GameEngine;
use starstrata::render::ui::{DeathEffect, DeathScreen, UiElement};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::escape_input::{open_load, replace_game};
use super::screens::{as_key, Cx, Outcome, Screen};
use super::state::UiState;

/// Whether the possessed person is dead.
fn player_dead(engine: &GameEngine) -> bool {
    engine
        .player()
        .and_then(|p| engine.health_of(p))
        .is_some_and(|h| h.stage == Stage::Dead)
}

/// Let go of the possessed person when they have died, and open the death
/// screen when nobody is alive and it is not open yet.
pub(super) fn after_deaths(engine: &mut GameEngine, ui: &mut UiState) {
    if player_dead(engine) {
        super::possession::lost(engine, ui);
    }
    if !engine.anyone_alive() && !ui.screens.game_over_open() {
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
        engine.anyone_alive()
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

    const DEADLY: PlayerCommand = PlayerCommand::DebugHurt {
        kind: DamageKind::Toxin,
        part: None,
        amount: 20_000,
    };

    /// The demo with everyone dead of poison.
    fn everyone_dead() -> GameEngine {
        let mut engine = GameEngine::new_demo_scene();
        let people: Vec<_> = starstrata::game::people::people(&engine.ecs)
            .map(|e| e.id())
            .collect();
        for who in people {
            engine.enqueue_for(who, DEADLY);
        }
        engine.tick();
        assert!(!engine.anyone_alive());
        engine
    }

    #[test]
    fn the_view_goes_free_when_the_possessed_person_dies() {
        let mut ui = UiState::default();
        let mut engine = GameEngine::new_demo_scene();
        let who = engine.player().unwrap();
        let died = format!("{} died", engine.person_name(who));
        engine.enqueue(DEADLY);
        engine.tick();
        assert!(player_dead(&engine));
        let place = (engine.view_grid().id, engine.view_z());
        ui.inventory.expanded = true;
        after_deaths(&mut engine, &mut ui);
        assert_eq!(engine.player(), None);
        assert_eq!((engine.view_grid().id, engine.view_z()), place);
        assert!(!ui.screens.any_open() && !ui.inventory.expanded);
        assert_eq!(ui.current_message(), Some(died.as_str()));
        // Tab does not go back to the dead.
        crate::app::graphics::possession::toggle(&mut engine, &mut ui);
        assert_eq!(engine.player(), None);
    }

    #[test]
    fn it_opens_once_when_nobody_is_left_and_pauses_the_game() {
        let mut ui = UiState::default();
        let mut alive = GameEngine::new_demo_scene();
        after_deaths(&mut alive, &mut ui);
        assert!(!ui.screens.any_open() && alive.player().is_some());
        let mut dead = everyone_dead();
        after_deaths(&mut dead, &mut ui);
        after_deaths(&mut dead, &mut ui);
        assert_eq!(ui.screens.iter().count(), 1);
        assert!(ui.screens.game_over_open() && ui.screens.pauses_game());
    }

    #[test]
    fn new_game_replaces_the_dead_game_and_closes_it() {
        let mut ui = UiState::default();
        let mut engine = everyone_dead();
        after_deaths(&mut engine, &mut ui);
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
        assert!(engine.anyone_alive());
        assert!(!ui.screens.any_open());
    }

    #[test]
    fn load_save_opens_the_load_list_above_it() {
        let mut ui = UiState::default();
        let mut engine = everyone_dead();
        after_deaths(&mut engine, &mut ui);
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
