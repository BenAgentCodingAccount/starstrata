//! The demo derelict: nobody's, dark, breached and stocked; looked at from
//! the free camera; docked with, salvaged and left; never mended by
//! itself; and its raider waiting for a dock.

use bevy_ecs::entity::Entity;

use crate::game::allegiance::allegiance_of;
use crate::game::atmosphere::STANDARD_AMOUNT;
use crate::game::attack::Attack;
use crate::game::blueprint::Blueprint;
use crate::game::demo_scene::{
    DERELICT_BREACH, DERELICT_TRANSFORM, SHUTTLE_TRANSFORM, STATION_MIN_X,
};
use crate::game::dock::{dock, undock};
use crate::game::equipment::{carried, Contents};
use crate::game::grid::{GridId, GridOwner, GridTransform};
use crate::game::medical::DamageKind;
use crate::game::pathfinding::find_path_across;
use crate::game::pawn_orders::{OrderQueue, PawnOrder};
use crate::game::read::with;
use crate::game::storage::unit_at;
use crate::game::structure_damage::hit_tile;
use crate::game::test_room::Crew;
use crate::game::world::{Item, PersistId, Position, TileKind};
use crate::game::GameEngine;

const EVA_HELMET: u16 = 28;
const FUEL: u16 = 95;
/// The shuttle, docked at the derelict's port: its own port on the tile
/// just east of it, unturned, as at the station.
const AT_THE_DERELICT: GridTransform = GridTransform::at_tile(142, 115, 0);

/// The derelict's grid.
pub(super) fn derelict(engine: &GameEngine) -> GridId {
    engine
        .grids()
        .iter()
        .find(|g| g.transform == DERELICT_TRANSFORM)
        .expect("the demo has its derelict")
        .id
}

fn shuttle() -> GridId {
    GridId(1)
}

fn on(grid: GridId, (x, y): (u16, u16)) -> Position {
    Position::new(grid, x, y, 0)
}

fn kinds_in(engine: &GameEngine, at: Position) -> Vec<u16> {
    let unit = unit_at(&engine.ecs, at).expect("a storage unit");
    let held = engine
        .ecs
        .get::<Contents>(unit)
        .map_or(Vec::new(), |c| c.0.clone());
    held.iter()
        .filter_map(|&e| engine.ecs.get::<Item>(e).map(|i| i.item_type_id))
        .collect()
}

fn raiders(engine: &GameEngine) -> Vec<Entity> {
    crate::game::people::people(&engine.ecs)
        .map(|e| e.id())
        .filter(|&e| !allegiance_of(&engine.ecs, e).is_player())
        .collect()
}

fn ticks(engine: &mut GameEngine, n: u32) {
    for _ in 0..n {
        engine.tick();
    }
}

/// Fly the shuttle (undocked first) to `to` and dock it there.
fn fly_shuttle(engine: &mut GameEngine, to: GridTransform) {
    let grids = engine.grids_mut();
    if grids.docks.parent_link(shuttle()).is_some() {
        undock(grids, shuttle(), |_| false).expect("undocks");
    }
    let ship = grids.get_mut(shuttle()).unwrap();
    ship.transform = to;
    ship.previous_transform = to;
    dock(grids, shuttle()).expect("docks there");
}

#[test]
fn the_derelict_is_nobodys_dark_breached_and_stocked() {
    let mut engine = GameEngine::new_demo_scene();
    let d = derelict(&engine);
    assert_eq!(engine.grids().get(d).unwrap().owner, GridOwner::Neutral);
    ticks(&mut engine, 200);
    let level = engine.grids().get(d).unwrap().level(0).unwrap();
    let (bx, by) = DERELICT_BREACH;
    assert_eq!(level.tile_map.tile(bx, by), Some(TileKind::Space));
    let store = level.atmos.mix(2, 5).total();
    assert!(
        store < u64::from(STANDARD_AMOUNT) / 20,
        "the store vented: {store}"
    );
    let hold = level.atmos.mix(12, 6).total();
    assert!(
        hold > u64::from(STANDARD_AMOUNT) * 9 / 10,
        "the hold kept its air: {hold}"
    );
    assert!(
        level
            .tile_map
            .fixtures()
            .keys()
            .all(|&(x, y, w)| !level.power.fixture_powered(x, y, w)),
        "dark: the reactor is out of fuel"
    );
    let found = raiders(&engine);
    assert_eq!(found.len(), 1, "one raider");
    assert_eq!(engine.ecs.get::<Position>(found[0]).unwrap().grid, d);
    assert!(kinds_in(&engine, on(d, (1, 3))).contains(&FUEL));
    assert!(kinds_in(&engine, on(d, (13, 3))).contains(&EVA_HELMET));
}

#[test]
fn the_free_camera_looks_at_the_derelict_and_back_moving_nobody() {
    let mut engine = GameEngine::new_demo_scene();
    let d = derelict(&engine);
    assert!(!engine.look_at_next_grid(true), "not while possessing");
    engine.release_player();
    let before = engine.canonical_hash();
    let mut seen = Vec::new();
    for _ in 0..engine.grids().len() {
        assert!(engine.look_at_next_grid(true));
        seen.push((engine.view_grid().id, engine.view_z()));
    }
    assert!(seen.contains(&(d, 0)), "{seen:?}");
    assert_eq!(
        seen.last().unwrap().0,
        GridId::PRIMARY,
        "round to the station"
    );
    assert!(engine.look_at_next_grid(false));
    assert!(engine.look_at_next_grid(false));
    assert_eq!(engine.view_grid().id, d, "back two: past the asteroid");
    assert_eq!(engine.canonical_hash(), before, "nobody moved");
}

#[test]
fn docked_at_the_derelict_crew_carry_salvage_home() {
    let mut engine = GameEngine::new_demo_scene();
    let d = derelict(&engine);
    for raider in raiders(&engine) {
        engine.ecs.despawn(raider);
    }
    fly_shuttle(&mut engine, AT_THE_DERELICT);
    let cabin = on(shuttle(), (7, 9));
    let hold = on(d, (12, 6));
    assert!(find_path_across(engine.grids(), engine.defs(), cabin, hold).is_some());
    // A crew member aboard the shuttle fetches a helmet from the hold.
    engine.release_player();
    let mut crew: Vec<(u64, Entity)> = with::<Crew>(&engine.ecs)
        .filter_map(|(e, _)| Some((e.get::<PersistId>()?.0, e.id())))
        .collect();
    crew.sort_unstable();
    let who = crew[0].1;
    engine.ecs.entity_mut(who).insert(cabin);
    let unit = unit_at(&engine.ecs, on(d, (13, 3))).unwrap();
    let helmet = engine
        .ecs
        .get::<Contents>(unit)
        .unwrap()
        .0
        .iter()
        .copied()
        .find(|&e| {
            engine
                .ecs
                .get::<Item>(e)
                .is_some_and(|i| i.item_type_id == EVA_HELMET)
        });
    let helmet = helmet.unwrap();
    let id = engine.ecs.get::<PersistId>(helmet).unwrap().0;
    assert!(engine.order(
        who,
        PawnOrder::PickUp {
            item: id,
            from: on(d, (13, 3))
        }
    ));
    for _ in 0..600 {
        engine.tick();
        if engine.ecs.get::<OrderQueue>(who).is_none() {
            break;
        }
    }
    let has = |e: &GameEngine| carried(&e.ecs, who).iter().any(|c| c.item == helmet);
    assert!(has(&engine), "fetched");
    // Through the dock, both its airlocks were sealed again behind them.
    let sealed = |e: &GameEngine, at: Position| {
        let map = &e.grids().get(at.grid).unwrap().level(0).unwrap().tile_map;
        matches!(
            map.state(at.x, at.y),
            Some(crate::game::TileState::Airlock { sealed: true })
        )
    };
    assert!(sealed(
        &engine,
        on(d, crate::game::demo_scene::DERELICT_PORT)
    ));
    assert!(sealed(
        &engine,
        on(shuttle(), crate::game::demo_scene::SHUTTLE_PORT)
    ));
    // Back aboard, the shuttle flies home and docks; they put it down on
    // the station.
    engine.ecs.entity_mut(who).insert(cabin);
    fly_shuttle(&mut engine, SHUTTLE_TRANSFORM);
    let home = Position::primary(110, 90);
    assert!(engine.order(who, PawnOrder::Drop { item: id, at: home }));
    for _ in 0..600 {
        engine.tick();
        if engine.ecs.get::<OrderQueue>(who).is_none() {
            break;
        }
    }
    assert_eq!(
        engine.ecs.get::<Position>(helmet).map(|p| p.grid),
        Some(GridId::PRIMARY)
    );
}

#[test]
fn a_wall_broken_on_the_derelict_is_not_planned_again() {
    let mut engine = GameEngine::new_demo_scene();
    let d = derelict(&engine);
    let mut grids = std::mem::take(engine.grids_mut());
    let blast = Attack::new(5000, DamageKind::Brute);
    let _ = hit_tile(&mut engine.ecs, &mut grids, on(d, (5, 0)), blast);
    let _ = hit_tile(
        &mut engine.ecs,
        &mut grids,
        Position::primary(STATION_MIN_X, 90),
        blast,
    );
    *engine.grids_mut() = grids;
    let planned: Vec<Position> = with::<Blueprint>(&engine.ecs)
        .filter_map(|(e, _)| e.get::<Position>().copied())
        .collect();
    assert!(planned.iter().all(|p| p.grid != d), "{planned:?}");
    assert!(
        planned.iter().any(|p| p.grid == GridId::PRIMARY),
        "the station's is"
    );
}

#[test]
fn the_raider_waits_until_a_dock_joins_it_to_someone() {
    let mut engine = GameEngine::new_demo_scene();
    let raider = raiders(&engine)[0];
    let x = |e: &GameEngine| e.ecs.get::<Position>(raider).unwrap().x;
    ticks(&mut engine, 100);
    assert!((5..=9).contains(&x(&engine)), "still in the engine room");
    // Crew aboard the shuttle, docked at its port.
    let mut crew: Vec<(u64, Entity)> = with::<Crew>(&engine.ecs)
        .filter_map(|(e, _)| Some((e.get::<PersistId>()?.0, e.id())))
        .collect();
    crew.sort_unstable();
    fly_shuttle(&mut engine, AT_THE_DERELICT);
    engine
        .ecs
        .entity_mut(crew[0].1)
        .insert(on(shuttle(), (7, 9)));
    let mut left = false;
    for _ in 0..200 {
        engine.tick();
        let at = engine.ecs.get::<Position>(raider).unwrap();
        if at.grid != derelict(&engine) || at.x >= 10 {
            left = true;
            break;
        }
    }
    assert!(left, "it came for them");
}
