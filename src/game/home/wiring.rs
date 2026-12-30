//! What runs under the floors and hangs on the walls of a drawn deck: a
//! cable along every wall and through every door, the pipes beside it, and
//! enough lights.

use std::collections::BTreeSet;

use crate::game::demo_scene::plan::{lay_air_pipes, lay_water_pipes};
use crate::game::fixtures::can_hang;
use crate::game::grid::GridId;
use crate::game::world::{Fixture, FixtureKind, Heading, SubfloorKind, TileKind, TileMap, BESIDE};
use crate::game::GameEngine;

type Tile = (u16, u16);

/// The tile `by` from `at`; far off the map past its top or left.
pub(super) fn beside(at: Tile, by: (i16, i16)) -> Tile {
    (
        at.0.wrapping_add_signed(by.0),
        at.1.wrapping_add_signed(by.1),
    )
}

/// Whether `kind` bounds a room.
fn bounds(kind: Option<TileKind>) -> bool {
    use TileKind::{Airlock, Door, EjectionChute, Space, Wall, Window};
    matches!(
        kind,
        None | Some(Wall | Window | Door | Airlock | EjectionChute | Space)
    )
}

/// Every room of `map`: the tiles that are joined without a door between.
pub(super) fn rooms(map: &TileMap) -> Vec<BTreeSet<Tile>> {
    let mut left: BTreeSet<Tile> = super::tiles(map)
        .filter(|&(x, y)| !bounds(map.tile(x, y)))
        .collect();
    let mut rooms = Vec::new();
    while let Some(first) = left.pop_first() {
        let (mut room, mut next) = (BTreeSet::from([first]), vec![first]);
        while let Some(at) = next.pop() {
            for by in BESIDE {
                let to = beside(at, by);
                if left.remove(&to) {
                    room.insert(to);
                    next.push(to);
                }
            }
        }
        rooms.push(room);
    }
    rooms
}

/// Lay a cable under every tile that touches a wall and through every door,
/// with the pipes for air and water, but for the rooms `by_hand`. None goes
/// beside a dock, so a docked ship's power stays its own.
pub(super) fn lay(map: &mut TileMap, by_hand: &[(Tile, Tile)]) {
    let drawn = |(x, y): Tile| {
        let inside =
            |&((x0, y0), (x1, y1)): &(Tile, Tile)| (x0..=x1).contains(&x) && (y0..=y1).contains(&y);
        by_hand.iter().any(inside)
    };
    let is =
        |at: Tile, kinds: &[TileKind]| map.tile(at.0, at.1).is_some_and(|k| kinds.contains(&k));
    let runs = |&at: &Tile| {
        use TileKind::{Airlock, Door, Open, Wall, Window};
        if drawn(at) || is(at, &[Open]) || BESIDE.iter().any(|&by| is(beside(at, by), &[Airlock])) {
            return false;
        }
        let round = (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy)));
        let mut round = round.map(|by| beside(at, by));
        is(at, &[Door]) || !bounds(map.tile(at.0, at.1)) && round.any(|at| is(at, &[Wall, Window]))
    };
    let laid: Vec<Tile> = super::tiles(map).filter(runs).collect();
    for (x, y) in laid {
        let cable = map.laid(x, y).with(SubfloorKind::Cable);
        let _ = map.set_laid(x, y, cable);
    }
    lay_air_pipes(map);
    lay_water_pipes(map);
}

/// Whether walls meet at `at`: such a corner is rounded off, so nothing
/// should hang there.
fn in_corner(map: &TileMap, at: Tile) -> bool {
    let wall = |side: usize| {
        let (x, y) = beside(at, BESIDE[side]);
        matches!(map.tile(x, y), Some(TileKind::Wall | TileKind::Window))
    };
    (wall(0) || wall(2)) && (wall(1) || wall(3))
}

/// How far apart a room's lights are, and those of a tunnel, which is dim.
const APART: u16 = 5;
const APART_IN_TUNNELS: u16 = 8;

/// Whether `room` is a tunnel: nowhere two tiles wide both ways.
pub(super) fn is_tunnel(room: &BTreeSet<Tile>) -> bool {
    let square = |&at: &Tile| {
        [(1, 0), (0, 1), (1, 1)]
            .iter()
            .all(|&by| room.contains(&beside(at, by)))
    };
    room.len() > 5 && !room.iter().any(square)
}

/// Hang lights along the walls of every room of `grid` that has cables,
/// where nothing hangs yet.
pub(super) fn light_up(engine: &mut GameEngine, grid: GridId) {
    let defs = engine.defs().clone();
    let Some(grid) = engine.grids_mut().get_mut(grid) else {
        return;
    };
    for (_, level) in grid.levels.iter_mut() {
        let map = &mut level.tile_map;
        for room in rooms(map) {
            let apart = match is_tunnel(&room) {
                true => APART_IN_TUNNELS,
                false => APART,
            };
            let mut lit: Vec<Tile> = Vec::new();
            for wall in [Heading::N, Heading::S, Heading::W, Heading::E] {
                for &(x, y) in &room {
                    let hangs = map.tile(x, y) == Some(TileKind::Floor)
                        && map.laid(x, y).contains(SubfloorKind::Cable)
                        && !in_corner(map, (x, y))
                        && map.fixture((x, y, wall)).is_none()
                        && can_hang(&defs, map, FixtureKind::WALL_LIGHT, (x, y, wall));
                    let far = |&(lx, ly): &Tile| lx.abs_diff(x).max(ly.abs_diff(y)) >= apart;
                    if hangs && lit.iter().all(far) {
                        let light = Fixture::new(FixtureKind::WALL_LIGHT);
                        let _ = map.set_fixture((x, y, wall), Some(light));
                        lit.push((x, y));
                    }
                }
            }
        }
    }
}
