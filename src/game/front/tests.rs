use super::*;
use crate::game::engine::GameEngine;
use crate::game::equipment::outside;
use crate::game::pawn_orders::{at_stand, PawnOrder};
use crate::game::storage;
use crate::game::world::{PersistId, PlayerCommand, Position, TileState};

const THING: (u16, u16) = (5, 5);

/// The test room with a `kind` on [`THING`] facing `facing`, its storage
/// unit (if it has one) made.
fn room(kind: TileKind, facing: Heading) -> GameEngine {
    let mut engine = GameEngine::new_with_test_room();
    let map = engine.tile_map_mut();
    map.set_tile(THING.0, THING.1, kind).unwrap();
    map.set_heading(THING.0, THING.1, facing).unwrap();
    let at = Position::primary(THING.0, THING.1);
    let now = Some(storage::Stands(kind, facing));
    storage::sync_tile(&mut engine.ecs, at, now);
    engine
}

/// Put the player on `at`, facing `facing`.
fn stand(engine: &mut GameEngine, at: (u16, u16), facing: Heading) {
    let player = engine.player().unwrap();
    let mut player = engine.ecs.entity_mut(player);
    player.insert((Position::primary(at.0, at.1), facing));
}

#[test]
fn the_front_side_and_its_corners_reach_and_no_other() {
    let from = |front| {
        let around = (4..=6).flat_map(|y| (4..=6).map(move |x| (x, y)));
        around
            .filter(|&user| reaches(front, THING, user))
            .collect::<Vec<_>>()
    };
    assert_eq!(from(Some(Heading::S)), [(4, 6), (5, 6), (6, 6)]);
    assert_eq!(from(Some(Heading::W)), [(4, 4), (4, 5), (4, 6)]);
    assert_eq!(from(None).len(), 9, "a bed is reached from all round");
}

#[test]
fn a_machine_is_switched_from_its_front_only() {
    let mut engine = room(TileKind::Machine, Heading::E);
    let off = Some(TileState::Machine { on: false });
    stand(&mut engine, (4, 5), Heading::E);
    engine.enqueue(PlayerCommand::Interact);
    engine.tick();
    assert_ne!(engine.tile_map().state(5, 5), off, "from behind");
    stand(&mut engine, (6, 5), Heading::W);
    engine.enqueue(PlayerCommand::Interact);
    engine.tick();
    assert_eq!(engine.tile_map().state(5, 5), off, "from the front");
}

#[test]
fn storage_is_reached_into_and_ordered_to_from_its_front() {
    let mut engine = room(TileKind::Storage, Heading::N);
    let player = engine.player().unwrap();
    let at = Position::primary(THING.0, THING.1);
    let unit = storage::unit_at(&engine.ecs, at).unwrap();
    for (from, reached) in [((5, 4), true), ((5, 6), false), ((4, 5), false)] {
        stand(&mut engine, from, Heading::S);
        let units = outside::reachable(&engine.ecs, player);
        assert_eq!(units.contains(&unit), reached, "from {from:?}");
        let world = &engine.ecs;
        let put_in = PawnOrder::Drop { item: 0, at };
        let grids = world.resource::<Grids>();
        assert_eq!(at_stand(world, grids, player, &put_in), reached);
        assert!(at_stand(world, grids, player, &PawnOrder::Repair(at)));
    }
    assert!(engine.ecs.get::<PersistId>(unit).is_some());
}

#[test]
fn a_blocked_thing_turns_to_an_open_side_and_an_open_one_stays() {
    for (beside, turned) in [
        (TileKind::Wall, true),
        (TileKind::Table, true),
        (TileKind::Floor, false),
    ] {
        let mut engine = room(TileKind::Storage, Heading::E);
        engine.tile_map_mut().set_tile(6, 5, beside).unwrap();
        engine.turn_to_open_sides();
        let facing = engine.tile_map().heading(5, 5);
        assert_eq!(facing != Heading::E, turned, "{beside:?}");
        let unit = storage::unit_at(&engine.ecs, Position::primary(5, 5)).unwrap();
        let known = engine.ecs.get::<crate::game::equipment::StorageUnit>(unit);
        assert_eq!(known.unwrap().front, Some(facing), "the unit knows");
    }
}

#[test]
fn nobody_can_use_what_faces_a_wall() {
    let mut engine = room(TileKind::Storage, Heading::E);
    let at = Position::primary(THING.0, THING.1);
    let unit = storage::unit_at(&engine.ecs, at).unwrap();
    let usable = |e: &GameEngine| storage::can_be_used(&e.ecs, e.grids(), unit);
    assert!(usable(&engine));
    engine
        .tile_map_mut()
        .set_tile(6, 5, TileKind::Wall)
        .unwrap();
    assert!(!usable(&engine));
}

/// The starting world has nothing that can't be used.
#[test]
fn every_front_in_the_demo_is_open() {
    let engine = GameEngine::new_demo_scene();
    for grid in engine.grids().iter() {
        for (z, level) in grid.levels.iter() {
            let map = &level.tile_map;
            for (x, y) in (0..map.height()).flat_map(|y| (0..map.width()).map(move |x| (x, y))) {
                let open = is_open(engine.defs(), level, (x, y), at(engine.defs(), map, x, y));
                assert!(open, "{} {x},{y},{z}", grid.name);
            }
        }
    }
}
