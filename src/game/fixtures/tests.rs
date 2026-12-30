//! Tests of wall fixtures: the rules on a map, and building, powering,
//! lighting, switching and saving them in a running game.

use super::*;
use crate::game::building::{plain, MadeOf};
use crate::game::test_support::*;
use crate::game::world::{Decoration, PlayerCommand, WorkingOn};

fn defs() -> &'static Defs {
    Defs::builtin()
}

/// A 6x6 floor map with a wall along row 0.
fn walled_map() -> TileMap {
    let mut map = TileMap::filled(6, 6, TileKind::Floor);
    for x in 0..6 {
        map.set_tile(x, 0, TileKind::Wall).unwrap();
    }
    map
}

const LIGHT: Fixture = Fixture::new(FixtureKind::WALL_LIGHT);

#[test]
fn a_light_hangs_on_a_wall_over_walkable_floor_only() {
    let mut map = walled_map();
    assert!(can_hang(
        defs(),
        &map,
        FixtureKind::WALL_LIGHT,
        (2, 1, Heading::N)
    ));
    // No wall on that side: floor all round.
    assert!(!can_hang(
        defs(),
        &map,
        FixtureKind::WALL_LIGHT,
        (2, 2, Heading::N)
    ));
    // The tile in front must be walkable (not Space, not a wall).
    map.set_tile(3, 1, TileKind::Space).unwrap();
    assert!(!can_hang(
        defs(),
        &map,
        FixtureKind::WALL_LIGHT,
        (3, 1, Heading::N)
    ));
    // Off the map's top edge.
    assert!(!can_hang(
        defs(),
        &map,
        FixtureKind::WALL_LIGHT,
        (2, 0, Heading::N)
    ));
}

#[test]
fn the_wall_offers_a_light_on_the_builders_side_then_its_removal() {
    let mut map = walled_map();
    // Standing on (2, 1), south of the wall at (2, 0).
    let mount = SiteAction::Mount {
        kind: FixtureKind::WALL_LIGHT,
        side: Heading::S,
    };
    let offered = options(defs(), &map, 2, 0, Heading::S);
    assert_eq!(offered[0], mount);
    assert_eq!(offered.len(), defs().fixtures.len());
    // The far side is off the map; a floor tile has no wall to hang on.
    assert!(options(defs(), &map, 2, 0, Heading::N).is_empty());
    assert!(options(defs(), &map, 2, 2, Heading::S).is_empty());
    assert!(finish(defs(), &mut map, 2, 0, mount, &MadeOf::default()).is_empty());
    assert_eq!(map.fixture((2, 1, Heading::N)), Some(LIGHT));
    let unmount = SiteAction::Unmount { side: Heading::S };
    assert_eq!(options(defs(), &map, 2, 0, Heading::S), vec![unmount]);
    assert_eq!(
        finish(defs(), &mut map, 2, 0, unmount, &MadeOf::default()),
        plain(&[(4, 1), (5, 1)])
    );
    assert!(map.fixtures().is_empty());
}

#[test]
fn a_mount_that_no_longer_fits_refunds_its_cost() {
    let mut map = walled_map();
    let mount = SiteAction::Mount {
        kind: FixtureKind::WALL_LIGHT,
        side: Heading::S,
    };
    map.set_tile(2, 0, TileKind::Floor).unwrap();
    assert_eq!(
        finish(defs(), &mut map, 2, 0, mount, &MadeOf::default()),
        plain(&[(4, 1), (5, 1)])
    );
    assert!(map.fixtures().is_empty());
}

#[test]
fn losing_the_wall_or_the_floor_in_front_takes_a_light_down() {
    let mut map = walled_map();
    map.set_fixture((2, 1, Heading::N), Some(LIGHT)).unwrap();
    map.set_fixture((3, 1, Heading::N), Some(LIGHT)).unwrap();
    // Nothing changed: nothing comes down.
    assert!(prune_around(defs(), &mut map, 2, 0).is_empty());
    // The wall at (2, 0) goes.
    map.set_tile(2, 0, TileKind::Floor).unwrap();
    assert_eq!(
        prune_around(defs(), &mut map, 2, 0),
        plain(&[(4, 1), (5, 1)])
    );
    assert_eq!(map.fixture((2, 1, Heading::N)), None);
    // A wall is built in front of the other.
    map.set_tile(3, 1, TileKind::Wall).unwrap();
    assert_eq!(
        prune_around(defs(), &mut map, 3, 1),
        plain(&[(4, 1), (5, 1)])
    );
    assert!(map.fixtures().is_empty());
}

#[test]
fn using_the_wall_from_below_or_the_tile_under_a_light_finds_it() {
    let mut map = walled_map();
    map.set_fixture((2, 1, Heading::N), Some(LIGHT)).unwrap();
    let at = |x, y| Position::primary(x, y);
    // From below it, using the wall.
    assert_eq!(
        use_target(defs(), &map, at(2, 1), at(2, 0)),
        Some((2, 1, Heading::N))
    );
    // From beside, using the tile it hangs over.
    assert_eq!(
        use_target(defs(), &map, at(3, 1), at(2, 1)),
        Some((2, 1, Heading::N))
    );
    // The wall next door has nothing on this side.
    assert_eq!(use_target(defs(), &map, at(3, 1), at(3, 0)), None);
    assert_eq!(toggle(&mut map, (2, 1, Heading::N)), Some(false));
    assert_eq!(toggle(&mut map, (2, 1, Heading::N)), Some(true));
    assert_eq!(toggle(&mut map, (4, 1, Heading::N)), None);
}

#[test]
fn hanging_or_switching_a_light_changes_the_maps_generation() {
    let mut map = walled_map();
    let g = map.generation();
    map.set_fixture((2, 1, Heading::N), Some(LIGHT)).unwrap();
    assert!(map.generation() > g);
    let g = map.generation();
    map.set_fixture((2, 1, Heading::N), Some(LIGHT)).unwrap();
    assert_eq!(
        map.generation(),
        g,
        "the same fixture again changes nothing"
    );
    toggle(&mut map, (2, 1, Heading::N));
    assert!(map.generation() > g);
}

// ---- In a running game: the test room, walls on its border ----

/// The test room with the player on (5, 8) facing the south wall (5, 9),
/// and a reactor at (2, 4) feeding a cable down x = 4 to (4, 8), beside
/// that tile.
fn powered_room() -> (GameEngine, Entity) {
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().unwrap();
    *engine.ecs.get_mut::<Position>(player).unwrap() = Position::primary(5, 8);
    engine.ecs.entity_mut(player).insert(Heading::S);
    for y in 4..=8 {
        engine
            .tile_map_mut()
            .lay(4, y, crate::game::world::SubfloorKind::Cable)
            .unwrap();
    }
    engine.spawn_with_id((Position::primary(2, 4), Decoration { kind: 1 }));
    (engine, player)
}

const UNDER: (u16, u16, Heading) = (5, 8, Heading::S);

fn mount_south() -> SiteAction {
    SiteAction::Mount {
        kind: FixtureKind::WALL_LIGHT,
        side: Heading::N,
    }
}

#[test]
fn the_player_builds_a_wall_light_from_the_floor_and_it_lights_up() {
    let (mut engine, player) = powered_room();
    give(&mut engine, player, 4, 1);
    give(&mut engine, player, 5, 1);
    place_and_work_site(&mut engine, player, 5, 9, mount_south(), 20);
    assert!(engine.ecs.get::<WorkingOn>(player).is_none(), "finished");
    assert_eq!(engine.tile_map().fixture(UNDER), Some(LIGHT));
    assert_eq!(held(&engine, player, 4), 0, "a steel sheet");
    assert_eq!(held(&engine, player, 5), 0, "and a cable coil");
    engine.tick();
    assert!(engine.power_status().fixture_powered(5, 8, Heading::S));
    assert_eq!(engine.light_map().light(5, 8).level, 15);
    // The wall is lit but stops it: the far side of the room is darker.
    assert!(engine.light_map().light(5, 1).level < 15);
}

#[test]
fn a_light_with_no_cable_stays_dark_and_switching_it_off_frees_its_power() {
    let (mut engine, _) = powered_room();
    engine
        .tile_map_mut()
        .set_fixture(UNDER, Some(LIGHT))
        .unwrap();
    engine.tick();
    let demand = engine.power_status().networks[0].demand;
    assert_eq!(demand, 2, "the light draws its 2");
    // Switch it off from below: E at the wall.
    engine.enqueue(PlayerCommand::Interact);
    engine.tick();
    assert_eq!(engine.take_notice(), Some("Switched off"));
    assert!(!engine.tile_map().fixture(UNDER).unwrap().on);
    assert_eq!(engine.power_status().networks[0].demand, 0);
    assert!(engine.power_status().powered_fixtures.is_empty());
    assert!(engine.light_map().light(5, 8).level < 15);
    // Cut the cable: switched on again, it has no power.
    engine.enqueue(PlayerCommand::Interact);
    engine.tick();
    engine
        .tile_map_mut()
        .set_laid(4, 8, crate::game::world::SubfloorSet::EMPTY)
        .unwrap();
    engine.tick();
    assert!(engine.tile_map().fixture(UNDER).unwrap().on);
    assert!(!engine.power_status().fixture_powered(5, 8, Heading::S));
    assert!(engine.light_map().light(5, 8).level < 15);
}

#[test]
fn a_cable_beside_the_wall_powers_it_too() {
    let (mut engine, _) = powered_room();
    // A light over (5, 1) on the north wall (5, 0), fed by a cable that
    // touches only the wall: up x = 4 to row 2, across to x = 3, up to
    // (4, 0) in the wall row, beside the wall and not beside (5, 1).
    for (x, y) in [(4, 3), (4, 2), (3, 2), (3, 1), (3, 0), (4, 0)] {
        engine
            .tile_map_mut()
            .lay(x, y, crate::game::world::SubfloorKind::Cable)
            .unwrap();
    }
    engine
        .tile_map_mut()
        .set_fixture((5, 1, Heading::N), Some(LIGHT))
        .unwrap();
    engine.tick();
    assert!(engine.power_status().fixture_powered(5, 1, Heading::N));
}

#[test]
fn taking_the_wall_down_drops_its_light_and_refunds_both() {
    let (mut engine, player) = powered_room();
    strip(&mut engine, player);
    engine
        .tile_map_mut()
        .set_fixture(UNDER, Some(LIGHT))
        .unwrap();
    place_and_work_site(&mut engine, player, 5, 9, SiteAction::Deconstruct, 20);
    assert_eq!(engine.tile_map().tile(5, 9), Some(TileKind::Floor));
    assert!(engine.tile_map().fixtures().is_empty());
    assert_eq!(
        held(&engine, player, 4),
        2,
        "the wall's sheet and the light's"
    );
    assert_eq!(held(&engine, player, 5), 1, "the light's cable coil");
}

#[test]
fn removing_a_light_refunds_it_and_cancelling_a_mount_refunds_its_cost() {
    let (mut engine, player) = powered_room();
    strip(&mut engine, player);
    engine
        .tile_map_mut()
        .set_fixture(UNDER, Some(LIGHT))
        .unwrap();
    let unmount = SiteAction::Unmount { side: Heading::N };
    place_and_work_site(&mut engine, player, 5, 9, unmount, 20);
    assert!(engine.tile_map().fixtures().is_empty());
    assert_eq!((held(&engine, player, 4), held(&engine, player, 5)), (1, 1));
    engine.enqueue(PlayerCommand::PlaceSite {
        action: mount_south(),
    });
    engine.tick();
    assert_eq!((held(&engine, player, 4), held(&engine, player, 5)), (0, 0));
    engine.enqueue(PlayerCommand::CancelSite);
    engine.tick();
    assert_eq!((held(&engine, player, 4), held(&engine, player, 5)), (1, 1));
}

#[test]
fn a_mount_from_the_wrong_side_is_refused() {
    let (mut engine, player) = powered_room();
    give(&mut engine, player, 4, 1);
    give(&mut engine, player, 5, 1);
    // The player is south of the wall; a light on its north side is
    // not theirs to place.
    engine.enqueue(PlayerCommand::PlaceSite {
        action: SiteAction::Mount {
            kind: FixtureKind::WALL_LIGHT,
            side: Heading::S,
        },
    });
    engine.tick();
    assert_eq!(held(&engine, player, 4), 1, "nothing taken");
}

#[test]
fn wall_lights_survive_a_save_switched_as_they_were() {
    let (mut engine, _) = powered_room();
    engine
        .tile_map_mut()
        .set_fixture(UNDER, Some(Fixture { on: false, ..LIGHT }))
        .unwrap();
    engine
        .tile_map_mut()
        .set_fixture((1, 1, Heading::W), Some(LIGHT))
        .unwrap();
    engine.tick();
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    assert_eq!(loaded.tile_map().fixtures(), engine.tile_map().fixtures());
    loaded.tick();
    engine.tick();
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    assert_eq!(loaded.power_status(), engine.power_status());
}
