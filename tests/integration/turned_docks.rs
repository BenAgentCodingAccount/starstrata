//! Ships docked at every quarter turn (0°, 90°, 180°, 270°): power, air and
//! paths cross the dock the same way whatever the turn, and the player
//! walks across.
//!
//! The scene: a station room with a reactor and a cable run to its east
//! port, and a small ship whose port is on the side that gives the turn,
//! with a lamp fed by a cable beside that port. The ship has no power of
//! its own and starts with no air.

use starstrata::game::atmosphere::GasMix;
use starstrata::game::dock::{dock, DockLink, PortRef};
use starstrata::game::engine::GameEngine;
use starstrata::game::grid::{GridId, GridTransform};
use starstrata::game::pathfinding::find_path_across;
use starstrata::game::world::{
    Decoration, Heading, MoveIntent, PlayerCommand, Position, TileKind, TileMap, TileState,
    Underlay,
};

/// The station's port: on the east wall, facing east.
const STATION_PORT: (u16, u16) = (8, 4);
/// The ship is `SHIP` x `SHIP` tiles, walled round, its lamp in the middle.
const SHIP: u16 = 5;
const LAMP: (u16, u16) = (2, 2);

/// A 14x9 map of space with a walled room (x 1 to 8, y 1 to 7), the port
/// on its east wall and a cable from the reactor's tile to the port.
fn station() -> TileMap {
    let mut map = TileMap::filled(14, 9, TileKind::Space);
    map.set_underlay(Underlay::Space);
    for y in 1..=7u16 {
        for x in 1..=8u16 {
            let edge = x == 1 || y == 1 || x == 8 || y == 7;
            let kind = if edge {
                TileKind::Wall
            } else {
                TileKind::Floor
            };
            map.set_tile(x, y, kind).unwrap();
        }
    }
    map.set_tile(STATION_PORT.0, STATION_PORT.1, TileKind::Airlock)
        .unwrap();
    for x in 4..=7 {
        map.lay(x, 4, starstrata::game::world::SubfloorKind::Cable)
            .unwrap();
    }
    map
}

/// The ship's port and its normal for a dock `turn` quarter turns round:
/// the side whose normal turns to face the station port (west).
fn ship_port(turn: u8) -> ((u16, u16), (i8, i8)) {
    match turn {
        0 => ((0, 2), (-1, 0)),
        1 => ((2, SHIP - 1), (0, 1)),
        2 => ((SHIP - 1, 2), (1, 0)),
        _ => ((2, 0), (0, -1)),
    }
}

/// A walled ship with its port for `turn`, a cable just inside the port
/// and a lamp beside the cable.
fn ship(turn: u8) -> TileMap {
    let mut map = TileMap::filled(SHIP, SHIP, TileKind::Floor);
    map.set_underlay(Underlay::Space);
    for y in 0..SHIP {
        for x in 0..SHIP {
            if x == 0 || y == 0 || x == SHIP - 1 || y == SHIP - 1 {
                map.set_tile(x, y, TileKind::Wall).unwrap();
            }
        }
    }
    let ((px, py), _) = ship_port(turn);
    map.set_tile(px, py, TileKind::Airlock).unwrap();
    let (cx, cy) = inside(turn);
    map.lay(cx, cy, starstrata::game::world::SubfloorKind::Cable)
        .unwrap();
    map.set_tile(LAMP.0, LAMP.1, TileKind::Lamp).unwrap();
    map
}

/// The ship tile just inside its port.
fn inside(turn: u8) -> (u16, u16) {
    let ((px, py), (nx, ny)) = ship_port(turn);
    (
        (i32::from(px) - i32::from(nx)) as u16,
        (i32::from(py) - i32::from(ny)) as u16,
    )
}

/// The station with a reactor and the player beside its port, and a ship
/// docked `turn` quarter turns round. Returns the engine and the ship.
fn docked(turn: u8) -> (GameEngine, GridId) {
    let mut engine = GameEngine::new(station());
    engine.spawn_with_id((Position::primary(3, 4), Decoration { kind: 1 }));
    let player = engine.spawn_with_id((Position::primary(7, 4), Heading::E));
    engine.set_player(player);
    let (tile, normal) = ship_port(turn);
    let link = DockLink::new(
        PortRef {
            grid: GridId::PRIMARY,
            tile: STATION_PORT,
            normal: (1, 0),
            z: 0,
        },
        PortRef {
            grid: GridId(1),
            tile,
            normal,
            z: 0,
        },
    );
    assert_eq!(link.turn, turn);
    let at: GridTransform = link.relative_transform();
    let ship = engine.grids_mut().spawn_grid(self::ship(turn), at, false);
    assert_eq!(ship, GridId(1));
    let made = dock(engine.grids_mut(), ship).expect("the ports are face to face");
    assert_eq!(made.turn, turn);
    (engine, ship)
}

fn unseal(engine: &mut GameEngine, grid: GridId, (x, y): (u16, u16)) {
    let map = &mut engine
        .grids_mut()
        .get_mut(grid)
        .unwrap()
        .level_mut(0)
        .unwrap()
        .tile_map;
    map.set_state(x, y, TileState::Airlock { sealed: false })
        .unwrap();
}

#[test]
fn power_crosses_a_dock_at_every_quarter_turn() {
    for turn in 0..4 {
        let (mut engine, ship) = docked(turn);
        engine.tick();
        let level = engine.grids().get(ship).unwrap().level(0).unwrap();
        assert!(
            level.power.powered.contains(&LAMP),
            "turn {turn}: the ship's lamp runs on the station's reactor"
        );
    }
}

#[test]
fn a_look_at_the_ships_lamp_shows_the_pooled_supply() {
    let (mut engine, ship) = docked(1);
    engine.tick();
    let player = engine.player().unwrap();
    *engine.ecs.get_mut::<Position>(player).unwrap() = Position::new(ship, 1, 1, 0);
    let look = engine.look_at(LAMP.0, LAMP.1).expect("on the ship");
    let net = look.network.expect("the lamp is on a network");
    // The ship has no reactor: the supply is the station's, across the dock.
    assert_eq!(net.supply, engine.defs().power_output(1));
    assert!(net.demand > 0, "the lamp draws");
}

#[test]
fn air_crosses_an_open_dock_at_every_quarter_turn() {
    for turn in 0..4 {
        let (mut engine, ship) = docked(turn);
        {
            let level = engine.grids_mut().primary_mut().level_mut(0).unwrap();
            for y in 2..=6 {
                for x in 2..=7 {
                    level.atmos.set_mix(x, y, GasMix::standard()).unwrap();
                }
            }
            level.atmos.notify_tile_change();
        }
        unseal(&mut engine, GridId::PRIMARY, STATION_PORT);
        unseal(&mut engine, ship, ship_port(turn).0);
        let total = |engine: &GameEngine| -> u64 {
            let mut sum = 0;
            for grid in engine.grids().iter() {
                let level = grid.level(0).unwrap();
                for y in 0..level.tile_map.height() {
                    for x in 0..level.tile_map.width() {
                        sum += level.atmos.mix(x, y).total();
                    }
                }
            }
            sum
        };
        let before = total(&engine);
        for _ in 0..200 {
            engine.tick();
        }
        let cabin = engine.grids().get(ship).unwrap().level(0).unwrap();
        assert!(
            cabin.atmos.mix(LAMP.0, LAMP.1).pressure_pa() > 0,
            "turn {turn}: air reached the ship's cabin"
        );
        assert_eq!(total(&engine), before, "turn {turn}: no air is lost");
    }
}

#[test]
fn paths_and_the_player_cross_a_dock_at_every_quarter_turn() {
    for turn in 0..4 {
        let (mut engine, ship) = docked(turn);
        // A sealed airlock blocks: open both ports first.
        unseal(&mut engine, GridId::PRIMARY, STATION_PORT);
        unseal(&mut engine, ship, ship_port(turn).0);
        let start = Position::primary(3, 3);
        let goal = Position::new(ship, LAMP.0, LAMP.1, 0);
        let path = find_path_across(engine.grids(), engine.defs(), start, goal)
            .unwrap_or_else(|| panic!("turn {turn}: a path into the ship"));
        assert_eq!(path.last(), Some(&goal));
        let port = Position::new(ship, ship_port(turn).0 .0, ship_port(turn).0 .1, 0);
        assert!(path.contains(&port), "turn {turn}: through the port");

        // The player walks east out of the station port onto the ship's
        // port, then on into the ship (its inward direction is its own).
        for _ in 0..2 {
            engine.enqueue(PlayerCommand::Move(MoveIntent::right()));
            engine.tick();
        }
        assert_eq!(engine.player_position(), Some(port), "turn {turn}");
        let (nx, ny) = ship_port(turn).1;
        engine.enqueue(PlayerCommand::Move(MoveIntent::new(-nx, -ny).unwrap()));
        engine.tick();
        let (ix, iy) = inside(turn);
        assert_eq!(
            engine.player_position(),
            Some(Position::new(ship, ix, iy, 0)),
            "turn {turn}: inside the ship"
        );
    }
}

/// The tile `p` is on, in its dock tree's root tiles.
fn in_root(engine: &GameEngine, p: Position) -> (i32, i32) {
    engine
        .grids()
        .docks
        .to_root_tile(p.grid, i32::from(p.x), i32::from(p.y))
}

#[test]
fn screen_keys_keep_their_way_across_a_turned_dock() {
    for turn in 0..4 {
        let (mut engine, ship) = docked(turn);
        unseal(&mut engine, GridId::PRIMARY, STATION_PORT);
        unseal(&mut engine, ship, ship_port(turn).0);
        // "Right" on screen is the station's east, the tree's: three steps
        // take the player out of the station port, onto the ship's port
        // and on into the ship, every one further east, however the ship
        // is turned (it never turns them back through the port).
        let mut east = in_root(&engine, engine.player_position().unwrap()).0;
        for step in 0..3 {
            engine.enqueue_tree_move(MoveIntent::right());
            engine.tick();
            let x = in_root(&engine, engine.player_position().unwrap()).0;
            assert_eq!(x, east + 1, "turn {turn}, step {step}: one tile east");
            east = x;
        }
        let (ix, iy) = inside(turn);
        assert_eq!(
            engine.player_position(),
            Some(Position::new(ship, ix, iy, 0)),
            "turn {turn}: inside the ship"
        );
    }
}

#[test]
fn tree_directions_turn_onto_the_players_grid() {
    for turn in 0..4u8 {
        let (mut engine, ship) = docked(turn);
        let player = engine.player().unwrap();
        let (ix, iy) = inside(turn);
        engine
            .ecs
            .entity_mut(player)
            .insert(Position::new(ship, ix, iy, 0));
        for tree in [Heading::N, Heading::E, Heading::S, Heading::W] {
            let local = engine.tree_to_player_grid(tree);
            // The ship's `local` points `tree` on the station.
            assert_eq!(local.turned(turn), tree, "turn {turn}, {tree:?}");
        }
    }
}

#[test]
fn aboard_a_turned_ship_the_screen_keeps_the_station_up() {
    for turn in 0..4u16 {
        let (mut engine, ship) = docked(turn as u8);
        let player = engine.player().unwrap();
        let (ix, iy) = inside(turn as u8);
        engine
            .ecs
            .entity_mut(player)
            .insert(Position::new(ship, ix, iy, 0));
        let snapshot = starstrata::render::build_snapshot(&engine);
        let view_turn = snapshot.grids.view_turn();
        assert_eq!(view_turn, turn * 0x4000, "turn {turn}");
        // The station, drawn in the ship's frame, lands unturned on screen
        // once the view turns.
        let station = &snapshot.grids.others[0];
        assert_eq!(
            station.pose.angle.wrapping_add(view_turn),
            0,
            "turn {turn}: the station is upright"
        );
    }
}
