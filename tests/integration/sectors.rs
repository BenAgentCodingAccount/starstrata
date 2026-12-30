//! A mining trip from end to end: out to the asteroid belt, back with ore,
//! and into the station's stockpile, all with a player's commands.

use starstrata::game::dock::undock;
use starstrata::game::grid::TRANSFORM_UNITS_PER_TILE as TILE;
use starstrata::game::mining;
use starstrata::game::sector::SectorId;
use starstrata::game::world::{Heading, Piloting, PlayerCommand, Position, TileKind};
use starstrata::game::{GameEngine, GridId};
use starstrata::render::snapshot::build_snapshot;

const SHIP: GridId = GridId(1);
/// Where the mining module hangs, facing east.
const MODULE: (u16, u16) = (13, 4);
const HELM: (u16, u16) = starstrata::game::demo_scene::SHUTTLE_HELM;
const ORES: [u16; 5] = [96, 97, 98, 105, 116];

/// The demo with a mining module on the undocked shuttle, the player at its
/// helm.
fn miner() -> GameEngine {
    let mut engine = GameEngine::new_demo_scene();
    undock(engine.grids_mut(), SHIP, |_| false).expect("starts docked");
    let ship = engine.grids_mut().get_mut(SHIP).unwrap();
    ship.mining_on = true;
    ship.auto_mine = true;
    let map = &mut ship.level_mut(0).unwrap().tile_map;
    map.set_tile(MODULE.0, MODULE.1, TileKind::MiningModule)
        .unwrap();
    map.set_heading(MODULE.0, MODULE.1, Heading::E).unwrap();
    let player = engine.player().unwrap();
    engine.ecs.entity_mut(player).insert((
        Position::new(SHIP, HELM.0, HELM.1 + 1, 0),
        Heading::N,
        Piloting::new(SHIP, 0, HELM),
    ));
    engine
}

/// Fly with the helm held at `(forward, strafe)` until `done`.
fn fly(engine: &mut GameEngine, helm: (i8, i8), done: impl Fn(&GameEngine) -> bool) {
    for _ in 0..1500 {
        if done(engine) {
            return;
        }
        engine.enqueue(PlayerCommand::Helm {
            forward: helm.0,
            strafe: helm.1,
            turn: 0,
        });
        engine.tick();
    }
    let at = engine.grids().get(SHIP).unwrap().transform;
    panic!("never got there with the helm at {helm:?}: {at:?}");
}

/// The shuttle's corner, in tiles.
fn at(engine: &GameEngine) -> (i64, i64) {
    let t = engine.grids().get(SHIP).unwrap().transform;
    (t.x.div_euclid(TILE), t.y.div_euclid(TILE))
}

fn can_go(engine: &GameEngine) -> bool {
    engine.transit_checks()[0].check.is_ok()
}

fn engage(engine: &mut GameEngine, to: SectorId) {
    engine.enqueue(PlayerCommand::Transit { to });
    engine.tick();
    assert_eq!(engine.take_notice(), Some("Under way"));
    let on_the_way = engine.grids().sector_of(SHIP);
    assert!(on_the_way.is_under_way());
    while engine.grids().sector_of(SHIP) == on_the_way {
        engine.tick();
    }
    assert_eq!(engine.grids().sector_of(SHIP), to);
}

/// Ore the player has, stockpiled or in all: the resource counter's figures.
fn ore(engine: &GameEngine, stockpiled: bool) -> u32 {
    let rows = engine.resources().into_iter().flat_map(|c| c.rows);
    let ores = rows.filter(|r| ORES.contains(&r.item));
    ores.map(|r| if stockpiled { r.stockpiled } else { r.owned })
        .map(|a| a.total)
        .sum()
}

/// The names of the grids drawn.
fn drawn(engine: &GameEngine) -> Vec<String> {
    let grids = build_snapshot(engine).grids;
    let ids = std::iter::once(grids.id).chain(grids.others.iter().map(|l| l.id));
    ids.map(|id| engine.grids().get(id).unwrap().label())
        .collect()
}

#[test]
fn ore_mined_in_the_belt_ends_up_in_the_stations_stockpile() {
    let mut engine = miner();
    // Not to the refinery: this is about the stockpile.
    engine.switch_machine(Position::primary(94, 97), false);
    assert_eq!(ore(&engine, false), 0);
    assert_eq!(
        drawn(&engine),
        ["Shuttle", "Station", "Outpost", "Derelict"]
    );

    // Clear of the station, then north until the drive can engage.
    fly(&mut engine, (0, 1), |e| at(e).0 >= 151);
    assert!(!can_go(&engine));
    fly(&mut engine, (1, 0), can_go);
    engage(&mut engine, SectorId::ASTEROID_BELT);
    let seen = drawn(&engine);
    assert_eq!(seen.len(), 6, "{seen:?}");
    assert!(seen[1..].iter().all(|n| n.starts_with("Asteroid")));

    // Level with the first asteroid, then up to it.
    let rock = engine.grids().iter().find(|g| g.name == "Asteroid 1");
    let middle = rock.unwrap();
    let half = i64::from(middle.level(0).unwrap().tile_map.height()) / 2;
    let row = middle.transform.y / TILE + half - i64::from(MODULE.1);
    let way = if at(&engine).1 < row { -1 } else { 1 };
    fly(&mut engine, (way, 0), |e| at(e).1 == row);
    let module = Position::new(SHIP, MODULE.0, MODULE.1, 0);
    fly(&mut engine, (0, 1), |e| {
        mining::target(e.grids(), e.defs(), module).is_some()
    });
    // It only reaches so far: keep closing in as the rock goes.
    fly(&mut engine, (0, 1), |e| ore(e, false) >= 4);
    assert_eq!(ore(&engine, true), 0, "aboard, in no stockpile");

    // A save in the belt goes on the same.
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).expect("loads");
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    for _ in 0..50 {
        loaded.tick();
        engine.tick();
    }
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());

    // Out between the asteroids, and home.
    fly(&mut engine, (0, -1), |e| at(e).0 <= -18);
    fly(&mut engine, (-1, 0), can_go);
    engage(&mut engine, SectorId::HOME);
    let aboard = ore(&engine, false);
    assert!(aboard >= 4, "the ore came along");
    let (x, y) = at(&engine);
    assert!((142..176).contains(&x) && (40..80).contains(&y), "{x}, {y}");

    // Down beside the station's port, and in.
    fly(&mut engine, (-1, 0), |e| at(e).1 >= 82);
    fly(&mut engine, (0, -1), |e| e.dock_check().is_ok());
    engine.enqueue(PlayerCommand::Dock);
    engine.tick();
    assert_eq!(engine.take_notice(), Some("Docked"));

    // Crew carry the ore into the storage room, which keeps materials from
    // the start; nothing on the shuttle does, so what is counted as in a
    // stockpile is on the station.
    engine.enqueue(PlayerCommand::LeaveHelm);
    engine.release_player();
    let mut said = Vec::new();
    for _ in 0..1200 {
        engine.tick();
        said.extend(engine.take_bulletin());
        if ore(&engine, true) > 0 {
            break;
        }
    }
    assert!(ore(&engine, true) > 0, "unloaded into the storage room");
    assert!(
        said.iter()
            .any(|s| s.contains(" is unloading ") && s.ends_with(" from Shuttle")),
        "{said:?}"
    );
    let log = &engine.activity().entries;
    let stored = |s: &str| s.contains(" from Shuttle to storage on Station");
    assert!(log.iter().any(|e| stored(&e.text)));
    assert!(ore(&engine, false) >= aboard, "none lost on the way");
}
