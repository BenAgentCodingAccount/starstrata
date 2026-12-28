//! The docking bridge: a ship at every dock, and a way outside whatever is
//! docked.

use super::*;
use crate::game::demo_scene::airlock::{EVA_ROOM, SUIT_ROOM};
use crate::game::demo_scene::pier::{END_PORT, NORTH_PORT, SOUTH_PORT};
use crate::game::dock::{compose, dock, port_normal, undock, DockLink, PortRef};
use crate::game::grid::{GridId, GridOwner};
use crate::game::level::{Level, Levels};
use crate::game::pathfinding::find_path_out;
use crate::game::raid::entry;
use crate::game::rng::SimRng;

const SHIP: GridId = GridId(1);

/// Fly `ship`, a shuttle, to the station's dock at `tile` and dock it.
fn dock_at(engine: &mut GameEngine, ship: GridId, tile: (u16, u16)) {
    let port = |grid, tile: (u16, u16), map: &TileMap| PortRef {
        grid,
        tile,
        z: 0,
        normal: port_normal(map, tile.0, tile.1).expect("a dock"),
    };
    let station = port(GridId::PRIMARY, tile, engine.tile_map());
    let grids = engine.grids_mut();
    if grids.docks.parent_link(ship).is_some() {
        undock(grids, ship, |_| false).unwrap();
    }
    let own = port(
        ship,
        SHUTTLE_PORT,
        &grids.get(ship).unwrap().level(0).unwrap().tile_map,
    );
    let link = DockLink::new(station, own);
    let there = compose(&grids.primary().transform, &link.relative_transform());
    let grid = grids.get_mut(ship).unwrap();
    (grid.transform, grid.previous_transform) = (there, there);
    let docked = dock(grids, ship).expect("docks");
    assert_eq!(docked.parent.tile, tile);
}

/// The demo with a shuttle at each of `docks`.
fn with_shuttles_at(docks: &[(u16, u16)]) -> GameEngine {
    let mut engine = GameEngine::new_demo_scene();
    undock(engine.grids_mut(), SHIP, |_| false).unwrap();
    for (n, &tile) in docks.iter().enumerate() {
        let ship = match n {
            0 => SHIP,
            _ => {
                let levels = Levels::single(Level::new(build_demo_shuttle()));
                let at = SHUTTLE_TRANSFORM;
                let id = engine.grids_mut().spawn_grid(levels, at, false);
                engine.grids_mut().get_mut(id).unwrap().owner = GridOwner::Player;
                id
            }
        };
        dock_at(&mut engine, ship, tile);
    }
    engine.tick();
    engine
}

#[test]
fn a_shuttle_fits_at_every_dock_at_once() {
    let engine = with_shuttles_at(&[SOUTH_PORT, NORTH_PORT, END_PORT]);
    assert_eq!(engine.grids().docks.links().len(), 3);
}

/// Traders and raiders find the docks left free, and never the suit room's
/// airlock, where no ship fits.
#[test]
fn visitors_take_the_free_docks_and_never_the_suit_rooms_airlock() {
    let engine = with_shuttles_at(&[END_PORT, SOUTH_PORT]);
    let far = engine.defs().trade.from_tiles;
    let mut taken = std::collections::BTreeSet::new();
    for seed in 1..=20 {
        let way = entry::choose(
            &engine.ecs,
            engine.grids(),
            GridId::PRIMARY,
            (&[true], far, false),
            &mut SimRng::new(seed),
        );
        taken.insert(way.expect("a free dock").tile);
    }
    assert_eq!(
        taken.into_iter().collect::<Vec<_>>(),
        [SUIT_ROOM.outer, NORTH_PORT]
    );
}

#[test]
fn the_suit_room_leads_outside_with_every_dock_taken() {
    let mut engine = with_shuttles_at(&[END_PORT, SOUTH_PORT, NORTH_PORT]);
    // The other way out is no help.
    let (x, y) = SUIT_ROOM.outer;
    engine
        .tile_map_mut()
        .set_tile(x, y, TileKind::Wall)
        .unwrap();
    let room = Position::primary(EVA_ROOM.outer.0 + 2, EVA_ROOM.outer.1);
    // Between it and the ship to the south, and north of the bridge.
    for (x, y) in [(124, 93), (118, 87)] {
        let to = Position::primary(x, y);
        let way = find_path_out(engine.grids(), engine.defs(), room, to, true);
        let way = way.unwrap_or_else(|| panic!("no way to {to:?}"));
        assert!(way.contains(&Position::primary(EVA_ROOM.outer.0, EVA_ROOM.outer.1)));
        assert!(way.iter().all(|p| p.grid == GridId::PRIMARY));
    }
}

/// A docked ship's power stays its own: the bridge's cables keep clear of
/// every dock.
#[test]
fn no_dock_joins_a_ships_power_to_the_stations() {
    let supply = |engine: &GameEngine| {
        let level = engine.base_level();
        assert_eq!(level.power.networks.len(), 1);
        level.power.networks[0].supply
    };
    let alone = supply(&with_shuttles_at(&[]));
    for dock in [END_PORT, SOUTH_PORT, NORTH_PORT] {
        assert_eq!(supply(&with_shuttles_at(&[dock])), alone, "{dock:?}");
    }
}
