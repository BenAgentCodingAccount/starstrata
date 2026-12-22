//! Tests of the debug menu in the window: F1, and what each row does,
//! possessed and in the free camera.

use super::*;
use starstrata::render::terminal::TerminalRenderer;
use starstrata::render::ui::debug_menu_rows;

const W: u32 = 1200;
const H: u32 = 800;

struct Window {
    engine: GameEngine,
    backend: RenderBackend,
    handler: WinitInputHandler,
    ui: UiState,
}

impl Window {
    fn new() -> Self {
        let mut backend = RenderBackend::new(Box::new(TerminalRenderer::new()));
        backend.resize(W, H).unwrap();
        Self {
            engine: GameEngine::new_demo_scene(),
            backend,
            handler: WinitInputHandler {
                window_size: (W, H),
                ..Default::default()
            },
            ui: UiState::default(),
        }
    }

    fn give(&mut self, input: StarstrataInput) -> bool {
        click(
            input,
            &mut self.engine,
            &mut self.backend,
            &mut self.handler,
            &mut self.ui,
        )
    }

    /// Left-click `tool`'s row; whether the menu took the click.
    fn pick(&mut self, tool: DebugTool) -> bool {
        let rows = debug_menu_rows((W, H));
        let (_, r) = rows.iter().find(|(t, _)| *t == tool).unwrap();
        self.give(StarstrataInput::MouseLeft {
            x: r.x + 5,
            y: r.y + 5,
        })
    }

    fn people(&mut self) -> usize {
        let mut q = self.engine.ecs.query::<&starstrata::game::medical::Body>();
        q.iter(&self.engine.ecs).count()
    }
}

#[test]
fn f1_opens_and_closes_it_and_closed_it_takes_no_clicks() {
    let mut w = Window::new();
    assert!(!w.pick(DebugTool::Readout), "closed: the click is not its");
    assert!(w.give(StarstrataInput::ToggleDebugMenu));
    assert!(w.ui.debug_menu);
    let drawn = elements(&w.engine, &mut w.backend, &w.handler, &w.ui);
    assert!(!drawn.is_empty());
    assert!(w.give(StarstrataInput::ToggleDebugMenu));
    assert!(elements(&w.engine, &mut w.backend, &w.handler, &w.ui).is_empty());
}

#[test]
fn a_click_on_a_view_switches_it_and_a_second_click_switches_it_back() {
    let mut w = Window::new();
    w.ui.debug_menu = true;
    for free in [false, true] {
        if free {
            w.engine.release_player();
        }
        for tool in DebugTool::VIEWS {
            let before = views_on(&w.ui.view).contains(&tool);
            assert!(w.pick(tool));
            assert_ne!(views_on(&w.ui.view).contains(&tool), before, "{tool:?}");
            assert!(w.pick(tool));
            assert_eq!(views_on(&w.ui.view).contains(&tool), before, "{tool:?}");
        }
    }
    // One atmosphere overlay at a time.
    w.pick(DebugTool::Pressure);
    w.pick(DebugTool::Temperature);
    assert_eq!(w.ui.view.atmos, AtmosOverlayMode::Temperature);
}

#[test]
fn a_right_click_on_a_row_does_nothing_but_is_the_menus() {
    let mut w = Window::new();
    w.ui.debug_menu = true;
    let (_, r) = debug_menu_rows((W, H))[0];
    assert!(w.give(StarstrataInput::MouseRight {
        x: r.x + 5,
        y: r.y + 5
    }));
    assert!(!w.ui.view.debug_overlay);
}

#[test]
fn actions_reach_the_game_and_raiders_and_fires_need_nobody_possessed() {
    let mut w = Window::new();
    w.ui.debug_menu = true;
    let queued = w.engine.queued_intents();
    w.pick(DebugTool::Hurt);
    w.pick(DebugTool::Heal);
    w.pick(DebugTool::NextGrid);
    assert_eq!(w.engine.queued_intents(), queued + 3);
    w.engine.release_player();
    let people = w.people();
    w.pick(DebugTool::Raiders);
    assert!(w.people() > people, "raiders came in the free camera");
    let burning = |w: &mut Window| {
        let mut q = w.engine.ecs.query::<&starstrata::game::fire::Burning>();
        q.iter(&w.engine.ecs).count()
    };
    assert_eq!(burning(&mut w), 0);
    w.pick(DebugTool::Fire);
    assert_eq!(burning(&mut w), 1);
}
