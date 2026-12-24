use super::*;
use crate::game::engine::GameEngine;
use crate::game::equipment::outside;
use crate::game::pawn_orders::{at_stand, PawnOrder};
use crate::game::storage;
use crate::game::world::{PlayerCommand, Position, TileState};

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
fn which_sides_a_thing_is_reached_from() {
    let from = |kind| {
        let access = Access::of(Defs::builtin(), kind, Heading::S);
        let around = (4..=6).flat_map(|y| (4..=6).map(move |x| (x, y)));
        around
            .filter(|&user| user != THING && access.reaches(THING, user))
            .collect::<Vec<_>>()
    };
    let front = [(4, 6), (5, 6), (6, 6)];
    assert_eq!(from(TileKind::Machine), front);
    assert_eq!(from(TileKind::Recharger), front);
    let but_behind = [(4, 5), (6, 5), (4, 6), (5, 6), (6, 6)];
    assert_eq!(from(TileKind::Locker), but_behind);
    assert_eq!(from(TileKind::Storage).len(), 8);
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

/// By hand and by order, from the sides it is used from; mended from any.
#[test]
fn units_are_used_from_their_sides_only() {
    let cases = [
        (TileKind::Storage, [true, true, true]),
        (TileKind::Locker, [true, true, false]),
        (TileKind::Recharger, [true, false, false]),
    ];
    for (kind, reached) in cases {
        let mut engine = room(kind, Heading::N);
        let player = engine.player().unwrap();
        let at = Position::primary(THING.0, THING.1);
        let unit = storage::unit_at(&engine.ecs, at).expect("a unit");
        // Before it, beside it, behind it.
        for (from, reached) in [(5, 4), (4, 5), (5, 6)].into_iter().zip(reached) {
            stand(&mut engine, from, Heading::S);
            let world = &engine.ecs;
            let units = outside::reachable(world, player);
            assert_eq!(units.contains(&unit), reached, "{kind:?} from {from:?}");
            let put_in = PawnOrder::Drop { item: 0, at };
            let grids = world.resource::<Grids>();
            assert_eq!(at_stand(world, grids, player, &put_in), reached);
            assert!(at_stand(world, grids, player, &PawnOrder::Repair(at)));
        }
    }
}

#[test]
fn a_blocked_thing_turns_to_an_open_side_and_an_open_one_stays() {
    for (kind, beside, turned) in [
        (TileKind::Recharger, TileKind::Wall, true),
        (TileKind::Recharger, TileKind::Table, true),
        (TileKind::Recharger, TileKind::Floor, false),
        // Its sides are open.
        (TileKind::Locker, TileKind::Wall, false),
        (TileKind::Storage, TileKind::Wall, false),
    ] {
        let mut engine = room(kind, Heading::E);
        engine.tile_map_mut().set_tile(6, 5, beside).unwrap();
        engine.turn_to_open_sides();
        let facing = engine.tile_map().heading(5, 5);
        assert_eq!(facing != Heading::E, turned, "{kind:?} by {beside:?}");
        let unit = storage::unit_at(&engine.ecs, Position::primary(5, 5)).unwrap();
        let known = engine.ecs.get::<crate::game::equipment::StorageUnit>(unit);
        assert_eq!(known.unwrap().access.facing, facing, "the unit knows");
    }
}

#[test]
fn nobody_can_use_what_has_all_its_sides_walled() {
    let mut engine = room(TileKind::Locker, Heading::E);
    let at = Position::primary(THING.0, THING.1);
    let unit = storage::unit_at(&engine.ecs, at).unwrap();
    for (x, y) in [(6, 5), (5, 4), (5, 6)] {
        assert!(storage::can_be_used(&engine.ecs, engine.grids(), unit));
        let map = engine.tile_map_mut();
        map.set_tile(x, y, TileKind::Wall).unwrap();
    }
    let usable = storage::can_be_used(&engine.ecs, engine.grids(), unit);
    assert!(!usable, "only its back is open");
}

/// Every tile of every level of the starting world: `(x, y)`, its level.
fn demo_tiles(engine: &GameEngine) -> Vec<((u16, u16), &Level)> {
    let levels = engine.grids().iter().flat_map(|g| g.levels.iter());
    levels
        .flat_map(|(_, level)| {
            let (w, h) = (level.tile_map.width(), level.tile_map.height());
            (0..h).flat_map(move |y| (0..w).map(move |x| ((x, y), level)))
        })
        .collect()
}

/// The starting world has nothing that can't be used.
#[test]
fn everything_in_the_demo_can_be_used() {
    let engine = GameEngine::new_demo_scene();
    for (at, level) in demo_tiles(&engine) {
        let access = Access::at(engine.defs(), &level.tile_map, at.0, at.1).unwrap();
        let any = access.from == UsedFrom::Any;
        assert!(any || access.is_open(engine.defs(), level, at), "{at:?}");
    }
}

/// Every locker of the starting world has its back to a wall and its front
/// clear.
#[test]
fn lockers_in_the_demo_stand_with_their_backs_to_the_wall() {
    let engine = GameEngine::new_demo_scene();
    let mut found = Vec::new();
    for ((x, y), level) in demo_tiles(&engine) {
        let map = &level.tile_map;
        if map.tile(x, y) != Some(TileKind::Locker) {
            continue;
        }
        let facing = map.heading(x, y);
        let next = |side: Heading| side.step(x, y).and_then(|(x, y)| map.tile(x, y));
        assert_eq!(next(facing.opposite()), Some(TileKind::Wall), "{x},{y}");
        assert_eq!(next(facing), Some(TileKind::Floor), "{x},{y}");
        found.push(facing);
    }
    let of = |way| found.iter().filter(|&&f| f == way).count();
    // The quarters' and the suit room's; the refinery's; the lounge's, the shuttle's, the outpost's.
    let ways = (of(Heading::S), of(Heading::N), of(Heading::W));
    assert_eq!(ways, (8, 4, 6));
}
