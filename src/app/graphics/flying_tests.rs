//! Tests of flying from the free camera with the keys and the mouse.

use super::*;
use crate::app::graphics::route_inputs;
use crate::app::winit_input::WinitInputHandler;
use starstrata::game::demo_scene::SHUTTLE_HELM;
use starstrata::game::grid::GridId;
use starstrata::render::terminal::TerminalRenderer;
use starstrata::render::RenderBackend;

struct Window {
    engine: GameEngine,
    backend: RenderBackend,
    handler: WinitInputHandler,
    ui: UiState,
}

impl Window {
    /// The controls just taken, with somebody on their way.
    fn new() -> Self {
        let mut engine = GameEngine::new_demo_scene();
        engine.release_player();
        engine.tick();
        let mut backend = RenderBackend::new(Box::new(TerminalRenderer::new()));
        backend.resize(1280, 720).unwrap();
        let mut ui = UiState::default();
        let (x, y) = SHUTTLE_HELM;
        let helm = Position::new(GridId(1), x, y, 0);
        take(helm, &[], &mut engine, &mut ui);
        assert!(ui.current_message().unwrap().contains("on the way"));
        let handler = WinitInputHandler {
            window_size: (1280, 720),
            ..Default::default()
        };
        Self {
            engine,
            backend,
            handler,
            ui,
        }
    }

    fn wait(mut self) -> Self {
        for _ in 0..6000 {
            self.engine.tick();
            if self.engine.flies_from_afar() {
                return self;
            }
        }
        panic!("nobody came");
    }

    fn press(&mut self, input: StarstrataInput) {
        self.handler.inputs.push(input);
        let (e, b) = (&mut self.engine, &mut self.backend);
        route_inputs(e, b, &mut self.handler, &mut self.ui);
    }
}

#[test]
fn esc_calls_off_whoever_is_on_the_way() {
    let mut w = Window::new();
    w.press(StarstrataInput::Back);
    assert_eq!(w.engine.controls_holder(), None);
    assert!(!w.ui.screens.any_open(), "no menu");
    w.press(StarstrataInput::Back);
    assert!(w.ui.screens.any_open(), "the menu again");
}

#[test]
fn esc_and_the_displays_key_hand_back() {
    for key in [StarstrataInput::Back, StarstrataInput::Interact] {
        let mut w = Window::new().wait();
        w.press(key);
        assert!(w.engine.is_camera_free(), "{key:?}");
        assert!(!w.ui.screens.any_open());
    }
}

#[test]
fn the_displays_keys_work_and_the_free_cameras_do_not() {
    let mut w = Window::new().wait();
    let docked = w.engine.piloted_grid_docked();
    assert!(docked);
    w.press(StarstrataInput::Reload);
    w.engine.tick();
    assert!(!w.engine.piloted_grid_docked(), "undocked");
    w.press(StarstrataInput::Build);
    assert!(!w.ui.screens.any_open());
    w.press(StarstrataInput::ItemMenu);
    assert!(w.ui.screens.any_open(), "the map");
}

#[test]
fn tab_possesses_the_pilot_at_the_helm() {
    let mut w = Window::new().wait();
    let pilot = w.engine.pilot();
    w.press(StarstrataInput::TogglePossession);
    assert_eq!(w.engine.player(), pilot);
    assert!(w.engine.piloting().is_some());
}
