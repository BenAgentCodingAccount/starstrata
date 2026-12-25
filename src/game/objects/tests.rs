//! Tests for object footprints: every tile of a reactor's 2 x 2 behaves as
//! if the reactor stood there.

use super::*;
use crate::game::construction::SiteAction;
use crate::game::test_support::*;
use crate::game::world::{MoveIntent, PlayerCommand, TileKind, TileMap};
use crate::game::GameEngine;

/// A reactor anchored at (4, 7) covers (4..=5, 6..=7). The player stands
/// at (5, 5) facing south, at (5, 6): the reactor's top-right tile.
fn engine_with_reactor() -> (GameEngine, Entity) {
    let mut engine = engine_with_test_room();
    let reactor = crate::game::spawn_with_id(
        &mut engine.ecs,
        (Position::primary(4, 7), Decoration { kind: 1 }),
    );
    engine.tick();
    (engine, reactor)
}

const REACTOR_TILES: [(u16, u16); 4] = [(4, 7), (5, 7), (4, 6), (5, 6)];

#[test]
fn the_reactor_covers_two_by_two_right_and_up() {
    let defs = Defs::builtin();
    let anchor = Position::primary(4, 7);
    let tiles: Vec<(u16, u16)> = footprint(defs, 1, anchor).iter().map(|p| p.xy()).collect();
    assert_eq!(tiles, REACTOR_TILES);
    for (x, y) in REACTOR_TILES {
        assert!(covers(defs, 1, anchor, Position::primary(x, y)));
    }
    for (x, y) in [(3, 7), (6, 7), (4, 8), (4, 5)] {
        assert!(
            !covers(defs, 1, anchor, Position::primary(x, y)),
            "({x}, {y})"
        );
    }
    assert!(
        !covers(defs, 1, anchor, Position::new(anchor.grid, 4, 7, 1)),
        "another level"
    );
}

#[test]
fn a_footprint_stops_at_the_maps_top_edge() {
    let tiles = footprint(Defs::builtin(), 1, Position::primary(3, 0));
    assert_eq!(
        tiles.iter().map(|p| p.xy()).collect::<Vec<_>>(),
        [(3, 0), (4, 0)]
    );
}

#[test]
fn every_tile_of_the_reactor_is_looked_at_as_the_reactor() {
    let (engine, reactor) = engine_with_reactor();
    for (x, y) in REACTOR_TILES {
        let found = object_at(&engine.ecs, Position::primary(x, y)).expect("covered");
        assert_eq!(found.entity, reactor);
        let look = engine.look_at(x, y).expect("in bounds");
        assert_eq!(
            look.decoration.map(|d| d.name),
            Some("Reactor".into()),
            "({x}, {y})"
        );
    }
    assert!(engine.look_at(6, 7).unwrap().decoration.is_none());
}

#[test]
fn every_tile_of_the_reactor_blocks_walking_and_offers_only_deconstruct() {
    let (engine, _) = engine_with_reactor();
    let level = engine.view_level();
    for (x, y) in REACTOR_TILES {
        assert!(level.blocked_by_object(x, y), "({x}, {y})");
        assert!(level.is_blocked(x, y));
        assert!(!crate::game::pathfinding::crew_can_stand(
            engine.defs(),
            level,
            x,
            y
        ));
        assert_eq!(
            site_options_at(&engine.ecs, &level.tile_map, Position::primary(x, y)),
            vec![SiteAction::Deconstruct]
        );
    }
    assert!(!level.blocked_by_object(6, 7));
}

#[test]
fn the_player_cannot_walk_onto_any_reactor_tile() {
    let (mut engine, _) = engine_with_reactor();
    engine.enqueue(PlayerCommand::Move(MoveIntent::down()));
    engine.tick();
    assert_eq!(player_pos(&engine).xy(), (5, 5), "(5, 6) is the reactor's");
}

#[test]
fn crew_paths_go_round_the_whole_footprint() {
    let (engine, _) = engine_with_reactor();
    let path = crate::game::pathfinding::find_path_across(
        engine.grids(),
        engine.defs(),
        Position::primary(3, 6),
        Position::primary(6, 6),
    )
    .expect("a way round");
    for (x, y) in REACTOR_TILES {
        assert!(
            !path.iter().any(|p| p.xy() == (x, y)),
            "steps on ({x}, {y})"
        );
    }
}

#[test]
fn building_on_a_reactor_tile_that_is_not_its_anchor_is_refused() {
    use crate::game::construction::Structure;
    let (mut engine, _) = engine_with_reactor();
    let player = engine.player().unwrap();
    give(&mut engine, player, 4, 5);
    engine.enqueue(PlayerCommand::PlaceSite {
        action: SiteAction::Build(Structure::Wall),
    });
    engine.tick();
    assert_eq!(sites_at(&mut engine, 5, 6), 0);
    assert_eq!(held(&engine, player, 4), 5, "nothing taken");
}

#[test]
fn deconstructing_any_reactor_tile_removes_it_and_refunds_its_cost() {
    let (mut engine, reactor) = engine_with_reactor();
    let player = engine.player().unwrap();
    let tile_before = engine.tile_map().tile(5, 6);
    engine.enqueue(PlayerCommand::PlaceSite {
        action: SiteAction::Deconstruct,
    });
    engine.tick();
    assert_eq!(
        engine.player_action().map(|a| a.kind),
        Some(crate::game::PlayerActionKind::DeconstructObject(1)),
        "the HUD names the reactor, not the floor under it"
    );
    place_and_work_site(&mut engine, player, 5, 6, SiteAction::Deconstruct, 25);
    assert!(
        engine.ecs.get_entity(reactor).is_none(),
        "the reactor is gone"
    );
    assert_eq!(sites_at(&mut engine, 5, 6), 0, "its site went with it");
    for &(kind, count) in &Defs::builtin().decoration(1).unwrap().cost {
        assert_eq!(held(&engine, player, kind), count, "{kind} back");
    }
    assert_eq!(engine.tile_map().tile(5, 6), tile_before, "the floor stays");
    engine.tick();
    for (x, y) in REACTOR_TILES {
        assert!(
            !engine.view_level().blocked_by_object(x, y),
            "({x}, {y}) is free"
        );
    }
}

#[test]
fn a_cable_beside_any_footprint_tile_takes_the_power() {
    use crate::game::power::{grid_networks, status_of, Producer};
    // A cable run touching only the reactor's top-right tile (5, 6).
    let mut map = TileMap::filled(10, 10, TileKind::Floor);
    for y in 2..=6 {
        map.lay(6, y, crate::game::world::SubfloorKind::Cable)
            .unwrap();
    }
    map.set_tile(7, 2, TileKind::Machine).unwrap();
    let reactor = Producer {
        at: Position::primary(4, 7),
        size: (2, 2),
        output: 20,
    };
    let status = status_of(&grid_networks(&map, &[reactor], |_, _, _| 5, |_| 5));
    assert_eq!(status.networks[0].supply, 20);
    let one_tile = Producer::single(reactor.at, 20);
    let status = status_of(&grid_networks(&map, &[one_tile], |_, _, _| 5, |_| 5));
    assert_eq!(
        status.networks[0].supply, 0,
        "a 1 x 1 at (4, 7) does not reach"
    );
}

#[test]
fn every_footprint_tile_shines() {
    let (engine, _) = engine_with_reactor();
    let light = |x, y| engine.view_level().light.light(x, y).level;
    let brightest = REACTOR_TILES
        .iter()
        .map(|&(x, y)| light(x, y))
        .max()
        .unwrap();
    for (x, y) in REACTOR_TILES {
        assert_eq!(light(x, y), brightest, "({x}, {y})");
    }
}
