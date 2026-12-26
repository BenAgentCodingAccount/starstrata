//! Tests that a click goes to the panel seen under it, not to one beneath.

use super::*;
use starstrata::game::demo_scene::SHUTTLE_HELM;
use starstrata::game::grid::GridId;
use starstrata::game::world::{Piloting, Position};
use starstrata::render::terminal::TerminalRenderer;
use starstrata::render::ui::widgets::close_button;

/// The window sizes tried, a monitor's full size among them.
const SIZES: [(u32, u32); 4] = [(1280, 720), (1920, 1009), (2560, 1369), (3840, 2089)];

struct Window {
    engine: GameEngine,
    backend: RenderBackend,
    handler: WinitInputHandler,
    ui: UiState,
}

impl Window {
    /// Someone possessed, with the log open.
    fn new(size: (u32, u32)) -> Self {
        let mut engine = GameEngine::new_demo_scene();
        engine.tick();
        let mut backend = RenderBackend::new(Box::new(TerminalRenderer::new()));
        backend.resize(size.0, size.1).unwrap();
        let mut ui = UiState::default();
        ui.activity.open = true;
        Self {
            engine,
            backend,
            handler: WinitInputHandler {
                window_size: size,
                ..Default::default()
            },
            ui,
        }
    }

    fn sit_at_the_helm(&mut self) {
        let player = self.engine.player().unwrap();
        let (x, y) = SHUTTLE_HELM;
        let ship = GridId(1);
        self.engine.ecs.entity_mut(player).insert((
            Position::new(ship, x, y + 1, 0),
            Piloting::new(ship, 0, SHUTTLE_HELM),
        ));
        self.engine.tick();
        assert!(self.engine.piloting().is_some());
    }

    fn close_the_log(&mut self) {
        let log = activity_panel::rect(&self.engine, &self.backend, &self.ui);
        let (x, y) = close_button(log).centre();
        self.handler
            .inputs
            .push(StarstrataInput::MouseLeft { x, y });
        super::super::route_inputs(
            &mut self.engine,
            &mut self.backend,
            &mut self.handler,
            &mut self.ui,
        );
    }
}

#[test]
fn the_logs_button_closes_it_at_a_helm() {
    for size in SIZES {
        let mut w = Window::new(size);
        w.sit_at_the_helm();
        w.close_the_log();
        assert!(!w.ui.activity.open, "{size:?}");
    }
}

#[test]
fn the_logs_button_closes_it_and_leaves_the_inventory_open() {
    for size in SIZES {
        let mut w = Window::new(size);
        w.ui.inventory.expanded = true;
        w.close_the_log();
        assert!(!w.ui.activity.open, "{size:?}");
        assert!(w.ui.inventory.expanded, "{size:?}");
    }
}

#[test]
fn a_click_beside_the_inventory_still_closes_it() {
    let mut w = Window::new((1920, 1009));
    w.ui.activity.open = false;
    w.ui.inventory.expanded = true;
    let at = (0..1000).map(|y| (1900.0, y as f32));
    let world = at
        .clone()
        .find(|&fb| super::at(fb, &w.engine, &w.backend, &w.ui).is_none());
    let (x, y) = world.unwrap();
    let (x, y) = (x as i32, y as i32);
    w.handler.inputs.push(StarstrataInput::MouseLeft { x, y });
    super::super::route_inputs(&mut w.engine, &mut w.backend, &mut w.handler, &mut w.ui);
    assert!(!w.ui.inventory.expanded);
}
