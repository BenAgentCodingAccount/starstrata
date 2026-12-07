//! Z-levels phase 2: every system works on the demo station's levels −1 and
//! +1, not only on level 0. Nothing moves between levels yet, so each test
//! places the player or things on a level directly.

use starstrata::game::demo_levels::{LADDER, LOWER_DECK, UPPER_DECK_HOLE};
use starstrata::game::engine::GameEngine;
use starstrata::game::pathfinding::find_path_across;
use starstrata::game::world::{
    Decoration, Heading, ItemContainer, PersistId, PlayerCommand, Position, TileKind, Underlay,
};
use starstrata::game::{GridId, SiteAction};
use starstrata::render::build_snapshot;

/// The demo scene with the player moved to `(x, y)` on level `z`, facing
/// `facing`.
fn demo_with_player_at(x: u16, y: u16, z: i16, facing: Heading) -> GameEngine {
    let mut engine = GameEngine::new_demo_scene();
    let player = engine.player().expect("the demo has a player");
    *engine.ecs.get_mut::<Position>(player).unwrap() = Position::new(GridId::PRIMARY, x, y, z);
    *engine.ecs.get_mut::<Heading>(player).unwrap() = facing;
    engine
}

fn tile(engine: &GameEngine, x: u16, y: u16, z: i16) -> Option<TileKind> {
    engine
        .grids
        .primary()
        .level(z)
        .and_then(|l| l.tile_map.tile(x, y))
}

#[test]
fn the_demo_station_has_three_levels() {
    let engine = GameEngine::new_demo_scene();
    let levels = &engine.grids.primary().levels;
    assert_eq!((levels.lowest(), levels.highest()), (-1, 1));
    let upper = &levels.get(1).unwrap().tile_map;
    assert_eq!(upper.underlay(), Underlay::Open);
    let (hx, hy) = UPPER_DECK_HOLE.min;
    assert_eq!(upper.tile(hx, hy), Some(TileKind::Open));
    // The deck has air at the start, like the base level.
    let air = levels.get(1).unwrap().atmos.mix(80, 84).pressure_pa();
    assert!(air > 90_000, "upper deck air {air} Pa");
}

#[test]
fn taking_up_a_floor_on_the_upper_deck_leaves_a_hole() {
    // Player on the upper deck, facing the floor at (81, 84).
    let mut engine = demo_with_player_at(80, 84, 1, Heading::E);
    let below = tile(&engine, 81, 84, 0);
    for _ in 0..2 {
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Deconstruct,
        });
        engine.tick();
        assert_eq!(engine.construction_sites_on(GridId::PRIMARY, 1).len(), 1);
        assert!(engine.construction_sites_on(GridId::PRIMARY, 0).is_empty());
        for _ in 0..25 {
            engine.tick();
        }
    }
    // Floor, then subfloor, came up: what is left is the Open underlay.
    assert_eq!(tile(&engine, 81, 84, 1), Some(TileKind::Open));
    // The level below is untouched.
    assert_eq!(tile(&engine, 81, 84, 0), below);
    // The refund landed in the player's inventory.
    let player = engine.player().unwrap();
    let held = engine
        .ecs
        .get::<ItemContainer>(player)
        .unwrap()
        .inventory
        .slots
        .iter()
        .flatten()
        .count();
    assert!(held > 0);
}

#[test]
fn items_are_picked_up_only_on_the_players_level() {
    // Player on the lower deck at (99, 80), facing east.
    let mut engine = demo_with_player_at(99, 80, -1, Heading::E);
    let spawn = |engine: &mut GameEngine, z: i16| {
        let item = engine.defs().new_item(1, 1);
        let e = engine.spawn_with_id((Position::new(GridId::PRIMARY, 100, 80, z), item));
        engine.ecs.get::<PersistId>(e).unwrap().0
    };
    let above = spawn(&mut engine, 0);
    let here = spawn(&mut engine, -1);
    let on_floor = |engine: &mut GameEngine, id: u64| {
        engine
            .ecs
            .query::<&PersistId>()
            .iter(&engine.ecs)
            .any(|p| p.0 == id)
    };
    // The item on level 0, at the same (x, y), is out of reach.
    engine.enqueue(PlayerCommand::PickUp {
        item: above,
        count: 1,
    });
    engine.tick();
    assert!(on_floor(&mut engine, above));
    engine.enqueue(PlayerCommand::PickUp {
        item: here,
        count: 1,
    });
    engine.tick();
    assert!(!on_floor(&mut engine, here), "picked up from its own level");
}

#[test]
fn air_escapes_only_from_the_breached_level() {
    let mut engine = GameEngine::new_demo_scene();
    // Breach the lower deck's west wall into space.
    let wall = (LOWER_DECK.min.0, 80);
    let lower = engine.grids.primary_mut().level_mut(-1).unwrap();
    lower
        .tile_map
        .set_tile(wall.0, wall.1, TileKind::Floor)
        .unwrap();
    let pressure = |engine: &GameEngine, z: i16| {
        let level = engine.grids.primary().level(z).unwrap();
        level.atmos.mix(wall.0 + 1, wall.1).pressure_pa()
    };
    let level0_before = pressure(&engine, 0);
    for _ in 0..60 {
        engine.tick();
    }
    let vented = pressure(&engine, -1);
    assert!(
        vented + 10_000 < level0_before,
        "the lower deck vents: {vented} Pa"
    );
    assert_eq!(pressure(&engine, 0), level0_before, "level 0 is untouched");
}

#[test]
fn power_and_light_stay_on_their_level() {
    let mut engine = GameEngine::new_demo_scene();
    // A reactor, a cable and a lamp on the lower deck.
    {
        let lower = engine.grids.primary_mut().level_mut(-1).unwrap();
        lower.tile_map.set_tile(96, 82, TileKind::Cable).unwrap();
        lower.tile_map.set_tile(97, 82, TileKind::Lamp).unwrap();
    }
    engine.spawn_with_id((
        Position::new(GridId::PRIMARY, 95, 82, -1),
        Decoration { kind: 1 },
    ));
    let level0_powered = engine
        .grids
        .primary()
        .level(0)
        .unwrap()
        .power
        .powered
        .clone();
    engine.tick();
    let lower = engine.grids.primary().level(-1).unwrap();
    assert!(
        lower.power.powered.contains(&(97, 82)),
        "the lamp is powered"
    );
    assert!(lower.light.light(97, 82).level > 0, "and lights the deck");
    let base = engine.grids.primary().level(0).unwrap();
    assert_eq!(base.power.powered, level0_powered);
}

#[test]
fn crew_paths_stay_on_their_level_and_never_cross_open() {
    let engine = GameEngine::new_demo_scene();
    let on = |x, y, z| Position::new(GridId::PRIMARY, x, y, z);
    let path = find_path_across(&engine.grids, on(93, 80, -1), on(LADDER.0, LADDER.1, -1))
        .expect("the lower deck is one room");
    assert!(path.iter().all(|p| p.z == -1));
    // Across the upper deck, around the hole.
    let hole = UPPER_DECK_HOLE;
    let (y, from, to) = (hole.min.1, hole.min.0 - 1, hole.max.0 + 1);
    let path = find_path_across(&engine.grids, on(from, y, 1), on(to, y, 1))
        .expect("there is a way round the hole");
    for step in &path {
        assert_eq!(step.z, 1);
        assert_ne!(tile(&engine, step.x, step.y, 1), Some(TileKind::Open));
    }
    assert!(
        path.len() > usize::from(to - from),
        "it goes round, not across"
    );
}

#[test]
fn the_view_follows_the_players_level() {
    let mut engine = demo_with_player_at(80, 84, 1, Heading::S);
    let snapshot = build_snapshot(&mut engine);
    assert_eq!(snapshot.level, 1);
    let (hx, hy) = UPPER_DECK_HOLE.min;
    let idx = usize::from(hy) * snapshot.width as usize + usize::from(hx);
    assert_eq!(snapshot.tiles[idx], TileKind::Open);
    // Only the player is drawn: the crew are on level 0.
    assert_eq!(snapshot.entities.len(), 1);
    let look = engine.look_at(hx, hy).expect("on the map");
    assert_eq!((look.z, look.tile), (1, TileKind::Open));
}
