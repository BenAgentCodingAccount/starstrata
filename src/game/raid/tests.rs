use super::*;
use crate::game::allegiance::allegiance_of;
use crate::game::medical::Body;
use crate::game::world::{TileMap, TileState};
use crate::game::GameEngine;

/// A walled 20 by 12 room full of air in open space, with an airlock in its
/// east wall if `airlock`, and one of the crew.
fn station(airlock: bool) -> GameEngine {
    let mut map = TileMap::filled(24, 16, TileKind::Space);
    for y in 2..14 {
        for x in 2..22 {
            let edge = x == 2 || y == 2 || x == 21 || y == 13;
            let kind = if edge {
                TileKind::Wall
            } else {
                TileKind::Floor
            };
            map.set_tile(x, y, kind).unwrap();
        }
    }
    if airlock {
        map.set_tile(21, 8, TileKind::Airlock).unwrap();
    }
    let mut engine = GameEngine::new(map);
    let level = engine.base_level_mut();
    level.atmos = crate::game::atmosphere::Atmosphere::new_filled(&level.tile_map);
    crate::game::test_support::spawn_crew_at(&mut engine, 5, 8);
    engine
}

fn launch_at(engine: &mut GameEngine) -> Option<GridId> {
    with_grids(&mut engine.ecs, |world, grids| {
        launch(world, grids, GridId::PRIMARY, 4)
    })
}

/// Ticks until the raid is at `stage`, at most `most`.
fn until(engine: &mut GameEngine, most: u32, there: impl Fn(&GameEngine) -> bool) -> u32 {
    for t in 0..most {
        if there(engine) {
            return t;
        }
        engine.tick();
    }
    panic!("not within {most} ticks: {:?}", raids(&engine.ecs));
}

fn aboard(engine: &GameEngine) -> bool {
    raids(&engine.ecs).iter().any(|r| r.stage == Stage::Aboard)
}

#[test]
fn a_raider_craft_docks_at_the_free_airlock_and_they_come_in() {
    let mut engine = station(true);
    let ship = launch_at(&mut engine).unwrap();
    let took = until(&mut engine, 400, aboard);
    assert!(took > 200, "{took}: seen some way off");
    let link = *engine.grids().docks.parent_link(ship).unwrap();
    assert_eq!(link.parent.tile, (21, 8));
    let crew = raids(&engine.ecs)[0].crew.clone();
    assert_eq!(crew.len(), 4);
    until(&mut engine, 200, |engine| {
        crew.iter().any(|&id| {
            let who = by_id(&engine.ecs, id).unwrap();
            engine.ecs.get::<Position>(who).unwrap().grid == GridId::PRIMARY
        })
    });
}

#[test]
fn with_no_airlock_free_they_cut_through_a_wall() {
    let mut engine = station(false);
    let ship = launch_at(&mut engine).unwrap();
    let walls = |engine: &GameEngine| {
        let map = &engine.grids().primary().level(0).unwrap().tile_map;
        let all = map.cells().0.iter();
        all.filter(|&&k| k == TileKind::Wall).count()
    };
    let before = walls(&engine);
    until(&mut engine, 700, aboard);
    assert_eq!(walls(&engine), before - 1);
    assert!(engine.grids().docks.parent_link(ship).is_some());
    let link = *engine.grids().docks.parent_link(ship).unwrap();
    let map = &engine.grids().primary().level(0).unwrap().tile_map;
    let (x, y) = link.parent.tile;
    assert_eq!(map.tile(x, y), Some(TileKind::Airlock));
    assert!(matches!(map.state(x, y), Some(TileState::Airlock { .. })));
}

#[test]
fn nobody_comes_where_there_is_nobody_to_find_or_no_way_in() {
    let mut empty = GameEngine::new(TileMap::filled(6, 6, TileKind::Space));
    assert_eq!(launch_at(&mut empty), None);
    assert_eq!(empty.grids().iter().count(), 1, "no ship either");
}

#[test]
fn beaten_their_craft_is_the_player_s() {
    let mut engine = station(true);
    let ship = launch_at(&mut engine).unwrap();
    until(&mut engine, 400, aboard);
    for id in raids(&engine.ecs)[0].crew.clone() {
        let who = by_id(&engine.ecs, id).unwrap();
        assert!(!allegiance_of(&engine.ecs, who).is_player());
        engine.ecs.get_mut::<Body>(who).unwrap().knocked_ticks = 50;
    }
    engine.tick();
    assert!(raids(&engine.ecs).is_empty());
    assert!(engine.grids().get(ship).unwrap().owner.is_player());
}

#[test]
fn a_raid_goes_on_the_same_after_a_load() {
    let mut engine = station(false);
    launch_at(&mut engine).unwrap();
    for _ in 0..100 {
        engine.tick();
    }
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    for _ in 0..400 {
        engine.tick();
        loaded.tick();
    }
    assert!(aboard(&engine));
    assert_eq!(engine.canonical_hash(), loaded.canonical_hash());
}
