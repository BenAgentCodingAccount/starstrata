//! Tests of the bar's clicks: tools taken in hand and put away, chips that
//! select and possess, grid tabs and alert pills that move the view and
//! nobody in it, and no bar while someone is possessed.

use super::*;
use starstrata::game::atmosphere::GasMix;
use starstrata::game::grid::GridId;
use starstrata::game::view::AlertKind;
use starstrata::game::world::Position;
use starstrata::render::rts_bar::button_rect;
use starstrata::render::terminal::TerminalRenderer;

const W: u32 = 1200;
const H: u32 = 800;

fn setup() -> (GameEngine, RenderBackend, WinitInputHandler, UiState) {
    let mut engine = GameEngine::new_demo_scene();
    engine.release_player();
    let mut backend = RenderBackend::new(Box::new(TerminalRenderer::new()));
    backend.resize(W, H).unwrap();
    let handler = WinitInputHandler {
        window_size: (W, H),
        ..Default::default()
    };
    (engine, backend, handler, UiState::default())
}

/// Left-click the middle of `button`; whether the bar took it.
fn press_on(
    button: BarButton,
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &mut UiState,
) -> bool {
    let r = button_rect(&model(engine, ui), W, H, button).expect("on the bar");
    let (x, y) = (r.x + r.w as i32 / 2, r.y + r.h as i32 / 2);
    click(
        StarstrataInput::MouseLeft { x, y },
        engine,
        backend,
        handler,
        ui,
    )
}

#[test]
fn the_tool_buttons_take_a_tool_in_hand_and_put_it_away() {
    let (mut engine, mut backend, handler, mut ui) = setup();
    let mut press = |b, ui: &mut UiState| {
        assert!(press_on(b, &mut engine, &mut backend, &handler, ui));
    };
    press(BarButton::Tool(BarTool::Deconstruct), &mut ui);
    assert_eq!(ui.build.tool, BuildTool::DeconstructRect);
    press(BarButton::Tool(BarTool::Cancel), &mut ui);
    assert_eq!(ui.build.tool, BuildTool::CancelRect);
    press(BarButton::Tool(BarTool::Cancel), &mut ui);
    assert!(!ui.build.active(), "a second click puts it away");
    press(BarButton::Tool(BarTool::Build), &mut ui);
    assert!(ui.screens.any_open(), "the palette");
    ui.screens.clear();
    press(BarButton::Map, &mut ui);
    assert!(ui.screens.any_open(), "the system map");
}

#[test]
fn a_grid_tab_moves_the_view_and_nobody() {
    let (mut engine, mut backend, handler, mut ui) = setup();
    let before = engine.canonical_hash();
    let derelict = engine
        .grids()
        .iter()
        .find(|g| g.name == "Derelict")
        .unwrap()
        .id;
    let tab = BarButton::Grid(derelict);
    assert!(press_on(tab, &mut engine, &mut backend, &handler, &mut ui));
    assert_eq!(engine.view_grid().id, derelict);
    let home = BarButton::Grid(GridId::PRIMARY);
    assert!(press_on(home, &mut engine, &mut backend, &handler, &mut ui));
    assert_eq!(engine.view_grid().id, GridId::PRIMARY);
    assert_eq!(engine.canonical_hash(), before, "nobody moved");
    let names: Vec<String> = model(&engine, &ui).grids.into_iter().map(|g| g.1).collect();
    assert_eq!(names, ["Station", "Shuttle", "Outpost", "Derelict"]);
}

#[test]
fn the_grid_tabs_are_the_sectors_and_the_players_grids_elsewhere() {
    use starstrata::game::sector::SectorId;
    let (mut engine, mut backend, handler, mut ui) = setup();
    let ship = GridId(1);
    starstrata::game::dock::undock(engine.grids_mut(), ship, |_| false).unwrap();
    engine.grids_mut().get_mut(ship).unwrap().sector = SectorId::ASTEROID_BELT;
    let names = |engine: &GameEngine, ui: &UiState| -> Vec<String> {
        model(engine, ui).grids.into_iter().map(|g| g.1).collect()
    };
    assert_eq!(
        names(&engine, &ui),
        ["Station", "Outpost", "Derelict", "Shuttle (Asteroid Belt)"]
    );
    // Its tab looks into the other sector, and the station's leads back.
    let tab = BarButton::Grid(ship);
    assert!(press_on(tab, &mut engine, &mut backend, &handler, &mut ui));
    assert_eq!(engine.view_grid().id, ship);
    let there = names(&engine, &ui);
    assert_eq!(there.first().unwrap(), "Shuttle");
    // Nobody has flown there, so there are no asteroids yet.
    assert_eq!(there[1..], ["Station (Home)"]);
}

#[test]
fn a_chip_selects_and_two_quick_clicks_possess() {
    let (mut engine, mut backend, handler, mut ui) = setup();
    let first = engine.roster()[1].clone();
    let chip = BarButton::Crew(first.id);
    assert!(press_on(chip, &mut engine, &mut backend, &handler, &mut ui));
    assert_eq!(ui.selection.ids(), [first.id]);
    assert_eq!(engine.player(), None);
    assert!(press_on(chip, &mut engine, &mut backend, &handler, &mut ui));
    assert_eq!(engine.player(), Some(first.who));
    // No bar while someone is possessed: the click is the world's.
    let r = button_rect(&BarModel::default(), W, H, BarButton::Tool(BarTool::Build)).unwrap();
    let at = StarstrataInput::MouseLeft {
        x: r.x + 4,
        y: r.y + 4,
    };
    assert!(!click(at, &mut engine, &mut backend, &handler, &mut ui));
    assert!(elements(&engine, &mut backend, &handler, &ui).is_empty());
}

#[test]
fn an_alert_pill_points_the_view_where_it_is() {
    let (mut engine, mut backend, handler, mut ui) = setup();
    // The lower deck's air gone at one tile.
    let at = Position::new(GridId::PRIMARY, 110, 84, -1);
    let deck = engine.grids_mut().primary_mut().level_mut(-1).unwrap();
    deck.atmos.set_mix(at.x, at.y, GasMix::empty()).unwrap();
    refresh_alerts(&engine, &mut ui);
    assert_eq!(model(&engine, &ui).alerts, [AlertKind::Vacuum]);
    assert_eq!(engine.view_z(), 0);
    let pill = BarButton::Alert(0);
    assert!(press_on(pill, &mut engine, &mut backend, &handler, &mut ui));
    assert_eq!((engine.view_grid().id, engine.view_z()), (at.grid, -1));
}

#[test]
fn alerts_are_looked_for_again_only_every_few_ticks() {
    let (mut engine, _, _, mut ui) = setup();
    refresh_alerts(&engine, &mut ui);
    // One of ours knocked down for a while.
    let who = engine.roster()[1].who;
    let body = engine.ecs.get_mut::<starstrata::game::medical::Body>(who);
    body.unwrap().knocked_ticks = 500;
    refresh_alerts(&engine, &mut ui);
    assert!(model(&engine, &ui).alerts.is_empty(), "kept");
    for _ in 0..ALERT_EVERY {
        engine.tick();
    }
    refresh_alerts(&engine, &mut ui);
    assert_eq!(model(&engine, &ui).alerts, [AlertKind::CrewDown]);
}
