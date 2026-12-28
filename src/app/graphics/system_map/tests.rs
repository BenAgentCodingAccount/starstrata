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
    map.chosen = MapPick::Site(to);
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
    let sector = engine.grids().sector_of(SHIP);
    let trip = engine.sector_map().trip_in(sector);
    assert_eq!(trip.unwrap().to, BELT);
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
    let on = |&at: &(f32, f32)| {
        map.hit_at(at, &engine, (1280, 720)) == MapHit::Pick(MapPick::Site(BELT))
    };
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
    let sector = engine.grids().sector_of(SHIP);
    let trip = engine.sector_map().trip_in(sector);
    assert_eq!(trip.unwrap().to, BELT);
}

#[test]
fn the_wheel_zooms_where_the_mouse_is_and_a_drag_moves_the_plot() {
    let engine = flying();
    let mut backend = RenderBackend::new(Box::new(TerminalRenderer::new()));
    backend.resize(1280, 720).unwrap();
    let win = (1280, 720);
    let mut map = SystemMapScreen::open(&engine, false);
    let camera = |m: &SystemMapScreen| m.glide(&m.view(&engine), win).to;
    let plot = map_plot(win);
    let belt = engine.sector_map().get(BELT).unwrap().coords;
    let at = camera(&map).pixel(plot, belt);
    let before = camera(&map).scale();
    map.wheel(2, (at.0 as f32, at.1 as f32), &engine, &mut backend);
    assert!(camera(&map).scale() > before);
    assert_eq!(
        camera(&map).pixel(plot, belt),
        at,
        "it stays under the mouse"
    );
    // Outside the plot the wheel does nothing.
    let was = camera(&map);
    map.wheel(-3, (3.0, 3.0), &engine, &mut backend);
    assert_eq!(camera(&map), was);

    map.camera.set(Some(Glide::still(was)));
    let (x, y) = plot.centre();
    for step in 0..=4 {
        let to = ((x + 10 * step) as f32, (y - 5 * step) as f32);
        map.drag(to, &engine, &mut backend);
    }
    let moved = camera(&map).pixel(plot, belt);
    assert!((moved.0 - at.0 - 40).abs() <= 1 && (moved.1 - at.1 + 20).abs() <= 1);
    // Let go, the mouse moves alone.
    map.point((x as f32, y as f32), &engine, &mut backend);
    assert_eq!(camera(&map).pixel(plot, belt), moved);
    assert!(map.grab.is_none());
}

#[test]
fn a_double_click_on_a_planet_shows_it_closer() {
    let mut engine = flying();
    let mut map = SystemMapScreen::open(&engine, false);
    let mut backend = RenderBackend::new(Box::new(TerminalRenderer::new()));
    backend.resize(1280, 720).unwrap();
    map.look_at(BodyId::SUN, &engine, &backend);
    let planet = engine.sector_map().body(BodyId::HOME_PLANET).unwrap();
    let whole = map.glide(&map.view(&engine), (1280, 720)).to;
    let (x, y) = whole.pixel(map_plot((1280, 720)), planet.coords);
    let mut ui = UiState::default();
    let mut handler = WinitInputHandler::default();
    for _ in 0..2 {
        let mut cx = Cx {
            engine: &mut engine,
            backend: &mut backend,
            handler: &mut handler,
            ui: &mut ui,
        };
        let click = Some((x as f32, y as f32));
        map.handle(StarstrataInput::MouseLeft { x: 0, y: 0 }, click, &mut cx);
    }
    assert_eq!(map.chosen, MapPick::Body(BodyId::HOME_PLANET));
    let to = map.glide(&map.view(&engine), (1280, 720)).to;
    assert!(to.scale() > 10.0 * whole.scale());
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

/// Aimed, the wheel turns no camera, the mouse turns the cone, and a click
/// sends it.
#[test]
fn a_ping_is_aimed_with_the_mouse_and_sent_with_a_click() {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    let mut backend = RenderBackend::new(Box::new(TerminalRenderer::new()));
    backend.resize(1280, 720).unwrap();
    let win = (1280, 720);
    let mut map = SystemMapScreen::open(&engine, false);
    let camera = |m: &SystemMapScreen, e: &GameEngine| m.glide(&m.view(e), win).to;
    let was = camera(&map, &engine);
    map.toggle_aim(&engine, win);
    let first = map.aim.expect("the demo has a radar");
    let from = was.pixel(map_plot(win), map.view(&engine).ping.from);
    let below = (from.0 as f32, (from.1 + 60) as f32);
    map.point(below, &engine, &mut backend);
    map.wheel(3, below, &engine, &mut backend);
    let aim = map.aim.unwrap();
    assert_eq!(aim.angle, 32768, "straight down");
    assert!(aim.width < first.width);
    assert_eq!(camera(&map, &engine), was);
    let mut ui = UiState::default();
    let mut handler = WinitInputHandler::default();
    let mut act = |map: &mut SystemMapScreen, engine: &mut GameEngine, input, click| {
        let mut cx = Cx {
            engine,
            backend: &mut backend,
            handler: &mut handler,
            ui: &mut ui,
        };
        map.handle(input, click, &mut cx)
    };
    act(&mut map, &mut engine, StarstrataInput::Right, None);
    assert!(map.aim.unwrap().angle > aim.angle, "keys turn it too");
    // Back stops aiming first, and does not close the map.
    let out = act(&mut map, &mut engine, StarstrataInput::Back, None);
    assert!(matches!(out, Outcome::Stay) && map.aim.is_none());
    map.toggle_aim(&engine, win);
    assert_eq!(map.aim.unwrap().width, aim.width, "as wide as the last");
    let click = StarstrataInput::MouseLeft { x: 0, y: 0 };
    act(&mut map, &mut engine, click, Some(below));
    assert!(map.aim.is_none());
    let sent = engine.radars().into_iter().any(|r| r.check.is_err());
    assert!(sent, "a radar was told to ping");
}
