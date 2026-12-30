//! The helm's display ([`starstrata::render::ui::console::helm`]): there
//! for as long as the possessed person is at a helm, or the player flies
//! through somebody who is (`flying.rs`), round the edges of the
//! screen, so the ship is flown with it on. Its buttons are clicked, or
//! pressed with the keys on them: F docks or undocks, X switches mining
//! mode and Z auto-mine, M opens the system map to pick where the ship goes, and E stands up.

use starstrata::game::view::HelmView;
use starstrata::game::world::PlayerCommand;
use starstrata::game::GameEngine;
use starstrata::render::ui::console::helm::{self, HelmKey};
use starstrata::render::ui::UiElement;
use starstrata::render::{RenderBackend, StarstrataInput};

use super::glue::window_to_fb;
use super::state::UiState;
use super::system_map::SystemMapScreen;
use super::tick_cache::TickCache;
use crate::app::winit_input::WinitInputHandler;

/// What the display shows, found once a tick.
pub(super) type HelmPanel = TickCache<Option<HelmView>>;

fn win(backend: &RenderBackend) -> (u32, u32) {
    (backend.width(), backend.height())
}

/// The display, at a helm; nothing away from one.
pub(super) fn elements(
    engine: &GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &mut UiState,
) -> Vec<UiElement> {
    if engine.piloting().is_none() {
        ui.helm.forget();
        return Vec::new();
    }
    ui.helm
        .refresh(engine.tick_count(), 1, || engine.helm_view());
    let cursor = handler.cursor.filter(|_| !ui.screens.any_open());
    let cursor = cursor.map(|(x, y)| {
        let (x, y) = window_to_fb(handler, backend, x as i32, y as i32);
        (x as i32, y as i32)
    });
    let view = ui.helm.get().as_ref();
    view.map_or(Vec::new(), |v| helm::elements(v, win(backend), cursor))
}

/// Whether the ship is in mining mode.
fn mines(engine: &GameEngine) -> bool {
    engine.mining_switch() == Some(true)
}

/// Whether framebuffer pixel `fb` is on the display.
pub(super) fn covers(fb: (f32, f32), engine: &GameEngine, backend: &RenderBackend) -> bool {
    let at = (fb.0 as i32, fb.1 as i32);
    engine.piloting().is_some() && helm::covers(win(backend), mines(engine), at)
}

/// Take `input` if it is one of the display's keys, or a click on it.
/// Returns whether it was taken.
pub(super) fn press(
    input: StarstrataInput,
    engine: &mut GameEngine,
    backend: &RenderBackend,
    handler: &WinitInputHandler,
    ui: &mut UiState,
) -> bool {
    use StarstrataInput as I;
    if engine.piloting().is_none() {
        return false;
    }
    let key = match input {
        I::Reload => Some(HelmKey::Dock),
        I::SwapHands => Some(HelmKey::Mining),
        I::Wield => Some(HelmKey::AutoMine),
        I::ItemMenu => Some(HelmKey::Map),
        I::Interact => Some(HelmKey::Leave),
        I::MouseLeft { x, y } | I::MouseRight { x, y } => {
            let fb = window_to_fb(handler, backend, x, y);
            if !covers(fb, engine, backend) {
                return false;
            }
            let left = matches!(input, I::MouseLeft { .. });
            let at = (fb.0 as i32, fb.1 as i32);
            helm::key_at(win(backend), mines(engine), at).filter(|_| left)
        }
        _ => return false,
    };
    if let Some(key) = key {
        act(key, engine, ui);
    }
    true
}

fn act(key: HelmKey, engine: &mut GameEngine, ui: &mut UiState) {
    match key {
        HelmKey::Dock if engine.piloted_grid_docked() => engine.enqueue(PlayerCommand::Undock),
        HelmKey::Dock => match engine.dock_check() {
            Ok(()) => engine.enqueue(PlayerCommand::Dock),
            Err(why) => ui.say(why),
        },
        HelmKey::Mining => match engine.mining_switch() {
            Some(on) => engine.enqueue(PlayerCommand::SetMining { on: !on }),
            None => ui.say("This ship has no mining module"),
        },
        HelmKey::AutoMine => match engine.mining_view() {
            Some(m) if m.on => engine.enqueue(PlayerCommand::SetAutoMine { on: !m.auto }),
            _ => ui.say("Auto-mine is for mining mode: X"),
        },
        HelmKey::Map => ui.screens.push(SystemMapScreen::open(engine, true)),
        HelmKey::Leave if engine.flies_from_afar() => super::flying::hand_back(engine, ui),
        HelmKey::Leave => engine.enqueue(PlayerCommand::LeaveHelm),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use starstrata::game::demo_scene::SHUTTLE_HELM as HELM;
    use starstrata::game::grid::GridId;
    use starstrata::game::world::{Piloting, Position};
    use starstrata::render::terminal::TerminalRenderer;

    const SHIP: GridId = GridId(1);

    struct Scene {
        engine: GameEngine,
        backend: RenderBackend,
        handler: WinitInputHandler,
        ui: UiState,
    }

    /// The player at the docked shuttle's helm.
    fn scene() -> Scene {
        let mut engine = GameEngine::new_demo_scene();
        let player = engine.player().unwrap();
        engine.ecs.entity_mut(player).insert((
            Position::new(SHIP, HELM.0, HELM.1 + 1, 0),
            Piloting::new(SHIP, 0, HELM),
        ));
        engine.tick();
        let mut backend = RenderBackend::new(Box::new(TerminalRenderer::new()));
        backend.resize(1280, 720).unwrap();
        Scene {
            engine,
            backend,
            handler: WinitInputHandler {
                window_size: (1280, 720),
                ..Default::default()
            },
            ui: UiState::default(),
        }
    }

    impl Scene {
        fn press(&mut self, input: StarstrataInput) -> bool {
            press(
                input,
                &mut self.engine,
                &self.backend,
                &self.handler,
                &mut self.ui,
            )
        }

        fn drawn(&mut self) -> usize {
            let Scene {
                engine,
                backend,
                handler,
                ui,
            } = self;
            elements(engine, backend, handler, ui).len()
        }
    }

    #[test]
    fn one_key_undocks_and_one_stands_up() {
        let mut s = scene();
        assert!(s.drawn() > 0, "it is there without being opened");
        assert!(s.press(StarstrataInput::Reload));
        s.engine.tick();
        assert!(!s.engine.piloted_grid_docked());
        assert!(s.press(StarstrataInput::Interact));
        s.engine.tick();
        assert!(s.engine.piloting().is_none());
        assert_eq!(s.drawn(), 0);
        assert!(!s.press(StarstrataInput::Reload), "the keys are the hands'");
    }

    #[test]
    fn auto_mine_is_switched_only_in_mining_mode() {
        let mut s = scene();
        let auto = |s: &Scene| s.engine.mining_view().unwrap().auto;
        assert!(s.press(StarstrataInput::Wield));
        assert!(s.ui.current_message().is_some(), "it says what it is for");
        s.engine.tick();
        assert!(!auto(&s));
        assert!(s.press(StarstrataInput::SwapHands));
        s.engine.tick();
        assert!(s.press(StarstrataInput::Wield));
        s.engine.tick();
        assert!(auto(&s));
    }

    #[test]
    fn clicks_on_it_are_its_own_and_say_why_nothing_comes_of_them() {
        let mut s = scene();
        let on = |key| {
            let all = (0..1280).flat_map(|x| (0..720).step_by(8).map(move |y| (x, y)));
            all.into_iter()
                .find(|&at| helm::key_at((1280, 720), false, at) == Some(key))
                .unwrap()
        };
        let (x, y) = on(HelmKey::Mining);
        assert!(s.press(StarstrataInput::MouseRight { x, y }));
        assert_eq!(s.ui.current_message(), None, "only the left button");
        assert!(s.press(StarstrataInput::MouseLeft { x, y }));
        assert_eq!(s.ui.current_message(), None, "the shuttle can mine");
        assert!(!s.press(StarstrataInput::MouseLeft { x: 640, y: 360 }));
        assert!(!s.press(StarstrataInput::Up), "it flies the ship");
        let (x, y) = on(HelmKey::Map);
        assert!(s.press(StarstrataInput::MouseLeft { x, y }));
        assert!(s.ui.screens.any_open());
    }
}
