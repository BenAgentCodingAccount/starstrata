//! Unit tests for docking: ports, links, finding a dock and undocking.

use super::find::{first_that_docks, DockRank};
use super::*;
use crate::game::world::Underlay;

/// A `w`x`h` room of floor walled round, with an airlock at `port`.
fn room(w: u16, h: u16, port: (u16, u16)) -> TileMap {
    let mut map = TileMap::filled(w, h, TileKind::Floor);
    map.set_underlay(Underlay::Space);
    for y in 0..h {
        for x in 0..w {
            if x == 0 || y == 0 || x == w - 1 || y == h - 1 {
                let _ = map.set_tile(x, y, TileKind::Wall);
            }
        }
    }
    let _ = map.set_tile(port.0, port.1, TileKind::Airlock);
    map
}

/// A station (anchored, 10x6 room in a 14x10 map of space, port east at
/// (10, 4)) and a 4x3 ship with its port at the west end, floating
/// just east of the station port.
fn station_and_ship(ship_at: GridTransform) -> (Grids, GridId, GridId) {
    let mut station = TileMap::filled(14, 10, TileKind::Space);
    station.set_underlay(Underlay::Space);
    for y in 1..=7u16 {
        for x in 1..=10u16 {
            let edge = x == 1 || y == 1 || x == 10 || y == 7;
            let kind = if edge {
                TileKind::Wall
            } else {
                TileKind::Floor
            };
            let _ = station.set_tile(x, y, kind);
        }
    }
    let _ = station.set_tile(10, 4, TileKind::Airlock);
    let mut grids = Grids::new();
    let s = grids.spawn_grid(station, GridTransform::IDENTITY, true);
    let ship = grids.spawn_grid(room(4, 3, (0, 1)), ship_at, false);
    (grids, s, ship)
}

#[test]
fn quarter_turns_map_tiles_and_directions_exactly() {
    assert_eq!(turn_tile(1, 0, 0), (-1, 0));
    assert_eq!(turn_tile(2, 2, 3), (-3, -4));
    assert_eq!(turn_tile(3, 2, 3), (3, -3));
    for t in 0..4 {
        for (x, y) in [(0, 0), (5, -2), (-7, 3)] {
            let back = turn_tile((4 - t) % 4, turn_tile(t, x, y).0, turn_tile(t, x, y).1);
            assert_eq!(back, (x, y));
        }
    }
    assert_eq!(turn_dir(1, (1, 0)), (0, 1));
    assert_eq!(turn_dir(3, (1, 0)), (0, -1));
}

#[test]
fn a_port_is_an_airlock_with_one_side_outside() {
    let map = room(5, 4, (0, 2));
    assert_eq!(port_normal(&map, 0, 2), Some((-1, 0)));
    assert_eq!(port_normal(&map, 1, 1), None); // floor
                                               // An airlock between two rooms opens to no outside: not a port.
    let mut map = room(5, 4, (2, 0));
    let _ = map.set_tile(2, 1, TileKind::Airlock);
    assert_eq!(port_normal(&map, 2, 1), None);
    assert_eq!(ports(&map), vec![((2, 0), (0, -1))]);
}

#[test]
fn a_link_puts_the_ports_face_to_face() {
    let link = DockLink::new(
        PortRef {
            grid: GridId(0),
            tile: (10, 4),
            normal: (1, 0),
            z: 0,
        },
        PortRef {
            grid: GridId(1),
            tile: (0, 1),
            normal: (-1, 0),
            z: 0,
        },
    );
    assert_eq!(link.turn, 0);
    assert_eq!(link.child_to_parent(0, 1), (11, 4));
    // A ship whose port faces down docks a quarter turn round.
    let link = DockLink::new(
        PortRef {
            grid: GridId(0),
            tile: (10, 4),
            normal: (1, 0),
            z: 0,
        },
        PortRef {
            grid: GridId(1),
            tile: (2, 3),
            normal: (0, 1),
            z: 0,
        },
    );
    assert_eq!(turn_dir(link.turn, (0, 1)), (-1, 0));
    assert_eq!(link.child_to_parent(2, 3), (11, 4));
    // The ship tile next in from the port lands one further out.
    assert_eq!(link.child_to_parent(2, 2), (12, 4));
}

#[test]
fn docking_snaps_the_ship_and_links_the_ports() {
    // Ship nearly in place: half a tile off and turned 10 degrees.
    let near = GridTransform {
        x: (11 << 16) + (1 << 15),
        y: 3 << 16,
        angle: 1820,
        level: 0,
    };
    let (mut grids, station, ship) = station_and_ship(near);
    let link = dock(&mut grids, ship).expect("in range");
    assert_eq!(link.parent.grid, station);
    assert_eq!(
        grids.get(ship).unwrap().transform,
        GridTransform::at_tile(11, 3, 0)
    );
    assert_eq!(grids.docks.root(ship), station);
    assert_eq!(grids.docks.tree(ship), vec![station, ship]);
    // Stepping east out of the station port lands in the ship's port.
    let from = Position::new(station, 10, 4, 0);
    assert_eq!(
        grids.docks.step_across(from, (1, 0)),
        Some((Position::new(ship, 0, 1, 0), (1, 0)))
    );
    assert_eq!(grids.docks.step_across(from, (0, 1)), None);
    assert_eq!(
        grids.docks.neighbour(Position::new(ship, 0, 1, 0), (-1, 0)),
        Some(from)
    );
    assert_eq!(grids.docks.to_root_tile(ship, 3, 2), (14, 5));
    // A second dock is refused.
    assert_eq!(find_dock(&grids, ship), Err("Already docked"));
}

#[test]
fn dock_needs_a_port_in_range_and_near_square() {
    let far = GridTransform::at_tile(20, 3, 0);
    let (grids, _, ship) = station_and_ship(far);
    assert_eq!(find_dock(&grids, ship), Err("No free port in range"));
    let turned = GridTransform {
        angle: 0x1000, // 22.5 degrees
        ..GridTransform::at_tile(11, 3, 0)
    };
    let (grids, _, ship) = station_and_ship(turned);
    assert_eq!(find_dock(&grids, ship), Err("No free port in range"));
    let (grids, station, _) = station_and_ship(GridTransform::at_tile(11, 3, 0));
    assert_eq!(
        find_dock(&grids, station),
        Err("Only a ship can dock: board one first")
    );
}

#[test]
fn dock_refuses_to_overlap() {
    let (mut grids, station, ship) = station_and_ship(GridTransform::at_tile(11, 3, 0));
    // A wall built outside the station where the ship would go.
    let _ = grids
        .get_mut(station)
        .unwrap()
        .level_mut(0)
        .unwrap()
        .tile_map
        .set_tile(13, 4, TileKind::Wall);
    assert_eq!(find_dock(&grids, ship), Err("Docking there would overlap"));
}

#[test]
fn undock_seals_both_ports_and_keeps_the_ship_where_it_is() {
    let (mut grids, station, ship) = station_and_ship(GridTransform::at_tile(11, 3, 0));
    dock(&mut grids, ship).unwrap();
    for (g, x, y) in [(station, 10, 4), (ship, 0, 1)] {
        let _ = grids
            .get_mut(g)
            .unwrap()
            .level_mut(0)
            .unwrap()
            .tile_map
            .set_state(x, y, TileState::Airlock { sealed: false });
    }
    let busy = Position::new(ship, 0, 1, 0);
    assert_eq!(
        undock(&mut grids, ship, |p| p == busy),
        Err("The port is not clear")
    );
    undock(&mut grids, ship, |_| false).unwrap();
    assert!(grids.docks.links().is_empty());
    assert_eq!(
        grids.get(ship).unwrap().transform,
        GridTransform::at_tile(11, 3, 0)
    );
    for (g, x, y) in [(station, 10, 4), (ship, 0, 1)] {
        assert_eq!(
            grids.get(g).unwrap().level(0).unwrap().tile_map.state(x, y),
            Some(TileState::Airlock { sealed: true })
        );
    }
    assert_eq!(undock(&mut grids, ship, |_| false), Err("Not docked"));
}

#[test]
fn turns_to_root_add_up_down_the_tree() {
    let mut docks = Docks::new();
    let port = |g: u16, x: u16, n: (i8, i8)| PortRef {
        grid: GridId(g),
        tile: (x, 0),
        normal: n,
        z: 0,
    };
    // Grid 1 docked upside down to 0; grid 2 a quarter turn round to 1.
    let half = DockLink::new(port(0, 5, (0, -1)), port(1, 2, (0, -1)));
    let quarter = DockLink::new(port(1, 7, (0, -1)), port(2, 1, (1, 0)));
    assert_eq!((half.turn, quarter.turn), (2, 1));
    docks.add(half).unwrap();
    docks.add(quarter).unwrap();
    assert_eq!(docks.turns_to_root(GridId(0)), 0, "the root");
    assert_eq!(docks.turns_to_root(GridId(1)), 2);
    assert_eq!(docks.turns_to_root(GridId(2)), 3);
    assert_eq!(docks.turns_to_root(GridId(9)), 0, "a free grid");
}

#[test]
fn links_form_a_tree_and_children_follow_the_root() {
    let mut docks = Docks::new();
    let port = |g: u16, x: u16, n: (i8, i8)| PortRef {
        grid: GridId(g),
        tile: (x, 0),
        normal: n,
        z: 0,
    };
    docks
        .add(DockLink::new(port(0, 5, (0, -1)), port(1, 2, (0, 1))))
        .unwrap();
    docks
        .add(DockLink::new(port(1, 7, (0, -1)), port(2, 1, (0, 1))))
        .unwrap();
    assert_eq!(docks.root(GridId(2)), GridId(0));
    assert_eq!(docks.tree(GridId(1)), vec![GridId(0), GridId(1), GridId(2)]);
    // Closing the loop is refused.
    assert_eq!(
        docks.add(DockLink::new(port(2, 9, (0, -1)), port(0, 3, (0, 1)))),
        Err("Those grids are already docked together")
    );
    assert_eq!(
        docks.add(DockLink::new(port(2, 9, (0, -1)), port(3, 3, (0, 1)))),
        Ok(())
    );
    assert_eq!(docks.root(GridId(3)), GridId(0));
}

#[test]
fn transforms_are_rebuilt_from_the_root() {
    let (mut grids, station, ship) = station_and_ship(GridTransform::at_tile(11, 3, 0));
    dock(&mut grids, ship).unwrap();
    // Move and turn the root: the ship follows exactly.
    grids.get_mut(station).unwrap().transform = GridTransform::at_tile(100, 50, 0x4000);
    update_transforms(&mut grids);
    let expected = compose(
        &GridTransform::at_tile(100, 50, 0x4000),
        &GridTransform::at_tile(11, 3, 0),
    );
    assert_eq!(grids.get(ship).unwrap().transform, expected);
    assert_eq!(expected, GridTransform::at_tile(97, 61, 0x4000));
}

#[test]
fn a_closer_pair_that_cannot_dock_does_not_hide_one_that_can() {
    let port = |grid, tile, normal| PortRef {
        grid: GridId(grid),
        tile,
        normal,
        z: 0,
    };
    let station = port(0, (10, 4), (1, 0));
    // Closest: a quarter turn, which the check below refuses (any reason
    // will do). Next: face to face.
    let turned = DockLink::new(station, port(1, (2, 3), (0, 1)));
    let straight = DockLink::new(station, port(1, (0, 1), (-1, 0)));
    assert_ne!(turned.turn, 0);
    let rank = |d2| -> DockRank { (d2, GridId(0), 0, (0, 0), 0, (0, 0)) };
    let candidates = [(rank(1), turned), (rank(4), straight)];
    let refuse_turned = |l: &DockLink| (l.turn != 0).then_some("turned");
    assert_eq!(first_that_docks(&candidates, refuse_turned), Ok(straight));
    // None can: the closest one's reason.
    assert_eq!(first_that_docks(&candidates, |_| Some("no")), Err("no"));
    assert_eq!(
        first_that_docks(&[], refuse_turned),
        Err("No free port in range")
    );
}

#[test]
fn a_link_whose_port_is_taken_down_is_dropped() {
    let near = GridTransform::at_tile(11, 3, 0);
    let (mut grids, station, ship) = station_and_ship(near);
    let link = dock(&mut grids, ship).expect("in range");
    assert!(
        drop_broken_links(&mut grids).is_empty(),
        "both ports intact"
    );
    // Deconstruct the station's port: the airlock becomes floor.
    let map = &mut grids
        .get_mut(station)
        .unwrap()
        .level_mut(0)
        .unwrap()
        .tile_map;
    map.set_tile(10, 4, TileKind::Floor).unwrap();
    assert_eq!(drop_broken_links(&mut grids), vec![link]);
    assert!(grids.docks.links().is_empty());
    assert_eq!(
        grids.docks.step_across(link.parent.position(), (1, 0)),
        None
    );
    assert_eq!(
        grids.get(ship).unwrap().transform,
        near,
        "the ship stays put"
    );
}
