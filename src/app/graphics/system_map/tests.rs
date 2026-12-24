use super::*;
use crate::app::graphics::screens::{handle_top, Cx};
use crate::app::graphics::state::UiState;
use crate::app::winit_input::WinitInputHandler;
use starstrata::game::demo_scene::SHUTTLE_HELM as HELM;
use starstrata::game::world::Piloting;
use starstrata::game::{GridId, GridTransform};
use starstrata::render::terminal::TerminalRenderer;

const SHIP: GridId = GridId(1);
const BELT: SectorId = SectorId::ASTEROID_BELT;

/// The demo's shuttle in space, clear of everything, the player at its
/// helm.
fn flying() -> GameEngine {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    let grids = engine.grids_mut();
    starstrata::game::dock::undock(grids, SHIP, |_| false).unwrap();
    grids.get_mut(SHIP).unwrap().transform = GridTransform::at_tile(900, 900, 0);
    let player = engine.player().unwrap();
    let at = starstrata::game::world::Position::new(SHIP, HELM.0, HELM.1 + 1, 0);
    let helm = Piloting::new(SHIP, 0, HELM);
    engine.ecs.entity_mut(player).insert((at, helm));
    engine
}

fn press(engine: &mut GameEngine, ui: &mut UiState, input: StarstrataInput) {
    let mut backend = RenderBackend::new(Box::new(TerminalRenderer::new()));
    let mut handler = WinitInputHandler::default();
    let mut cx = Cx {
        engine,
        backend: &mut backend,
        handler: &mut handler,
        ui,
    };
    handle_top(input, None, &mut cx);
}

fn open(engine: &GameEngine, helm: bool, to: SectorId) -> UiState {
    let mut ui = UiState::default();
    let mut map = SystemMapScreen::open(engine, helm);
    map.chosen = to;
    ui.screens.push(map);
    ui
}

#[test]
fn the_map_of_a_helm_sends_the_ship_and_closes() {
    let mut engine = flying();
    let mut ui = open(&engine, true, BELT);
    press(&mut engine, &mut ui, StarstrataInput::Confirm);
    assert!(!ui.screens.any_open());
    engine.tick();
    assert_eq!(engine.grids().sector_of(SHIP), BELT);
}

#[test]
fn a_map_opened_elsewhere_only_shows() {
    let mut engine = flying();
    let mut ui = open(&engine, false, BELT);
    press(&mut engine, &mut ui, StarstrataInput::Confirm);
    assert!(ui.screens.any_open());
    engine.tick();
    assert_eq!(engine.grids().sector_of(SHIP), SectorId::HOME);
    press(&mut engine, &mut ui, StarstrataInput::ItemMenu);
    assert!(!ui.screens.any_open(), "the key that opens it closes it");
}

#[test]
fn a_double_click_on_a_site_goes_there() {
    let mut engine = flying();
    let mut ui = open(&engine, true, BELT);
    let mut backend = RenderBackend::new(Box::new(TerminalRenderer::new()));
    backend.resize(1280, 720).unwrap();
    let mut handler = WinitInputHandler::default();
    let map = SystemMapScreen::open(&engine, true);
    let mut all = (0..720).flat_map(|y| (0..1280).map(move |x| (x as f32, y as f32)));
    let on = |&at: &(f32, f32)| map.hit_at(at, &engine, (1280, 720)) == MapHit::Site(BELT);
    let at = all.find(on).expect("its mark");
    for open_after in [true, false] {
        let mut cx = Cx {
            engine: &mut engine,
            backend: &mut backend,
            handler: &mut handler,
            ui: &mut ui,
        };
        handle_top(StarstrataInput::MouseLeft { x: 0, y: 0 }, Some(at), &mut cx);
        assert_eq!(ui.screens.any_open(), open_after);
    }
    engine.tick();
    assert_eq!(engine.grids().sector_of(SHIP), BELT);
}

#[test]
fn it_closes_when_the_helm_is_left() {
    let mut engine = flying();
    let map = SystemMapScreen::open(&engine, true);
    assert!(!map.stale(&engine));
    let player = engine.player().unwrap();
    engine.ecs.entity_mut(player).remove::<Piloting>();
    assert!(map.stale(&engine));
    assert!(!SystemMapScreen::open(&engine, false).stale(&engine));
}

/// Send `input` to the game with nothing open; whether something opened.
fn opens(engine: &mut GameEngine, input: StarstrataInput) -> bool {
    let mut backend = RenderBackend::new(Box::new(TerminalRenderer::new()));
    let mut handler = WinitInputHandler::default();
    let mut ui = UiState::default();
    let game = crate::app::graphics::game_input::handle_game_input;
    game(input, engine, &mut backend, &mut handler, &mut ui);
    ui.screens.any_open()
}

#[test]
fn its_key_opens_it_possessed_or_not() {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    assert!(opens(&mut engine, StarstrataInput::ItemMenu));
    engine.release_player();
    assert!(opens(&mut engine, StarstrataInput::ItemMenu));
}

#[test]
fn using_a_console_mans_it_and_opens_the_map() {
    use starstrata::game::world::{Heading, Position, TileKind, WorkingOn};
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    let map = &engine.base_level().tile_map;
    let mut tiles = (0..map.height()).flat_map(|y| (0..map.width()).map(move |x| (x, y)));
    let at = tiles.find(|&(x, y)| map.tile(x, y) == Some(TileKind::SensorConsole));
    let (x, y) = at.expect("the station has one");
    let console = Position::primary(x, y);
    let who = engine.player().unwrap();
    // It faces south.
    let front = console.with_xy(console.x, console.y + 1);
    engine.ecs.entity_mut(who).insert((front, Heading::N));
    assert_eq!(engine.faced_console(), Some(console));
    assert!(opens(&mut engine, StarstrataInput::Interact));
    engine.tick();
    let on = engine.ecs.get::<WorkingOn>(who).map(|w| w.0);
    assert_eq!(on, Some(console));
}
