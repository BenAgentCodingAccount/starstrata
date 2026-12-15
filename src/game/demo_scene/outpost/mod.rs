//! The demo outpost: a second station, anchored out in space east of the
//! main one, for a ship to fly to and dock with (`docs/design/grids.md`).
//!
//! Two levels, each one sealed room the size of the map:
//!
//! ```text
//! level 0                level -1
//!    0123456789abcd         0123456789abcd
//!  0 ##############       0 ##############
//!  1 #............#       1 #............#
//!  2 #.L..........#       2 #............#
//!  3 #.C.H........#       3 #...H.....L..#
//!  4 #.C..........#       4 #.........C..#
//!  5 ACC..........A       5 #.........C..#
//!  6 #.CR.........#       6 #.........C..#
//!  7 #.C......X...#       7 #........XC..#
//!  8 #.CCCCCCCC...#       8 #............#
//!  9 #............#       9 #............#
//! 10 ##############      10 ##############
//! ```
//! `A` airlocks (its ports, west and east), `L` lamps, `C` cable, `H` the
//! ladder between the levels, `X` a cable riser joining them, `R` where the
//! reactor (an entity) stands on floor. Both lamps share the reactor.

use crate::game::grid::GridTransform;
use crate::game::level::{Level, Levels};
use crate::game::world::{TileKind, TileMap, Underlay};

/// The outpost's size in tiles (every level).
pub const OUTPOST_WIDTH: u16 = 14;
/// The outpost's size in tiles (every level).
pub const OUTPOST_HEIGHT: u16 = 11;

/// Where the outpost sits: about 40 tiles east of the station's hull
/// (which ends at x 116), level with its corridor, unturned, its level 0 on
/// world level 0.
pub const OUTPOST_TRANSFORM: GridTransform = GridTransform::at_tile(156, 85, 0);

/// The outpost's ports, on level 0: west (a ship docks there turned half
/// round) and east (a ship docks there unturned, like at the station).
pub const OUTPOST_PORTS: [(u16, u16); 2] = [(0, 5), (13, 5)];

/// Where the outpost's reactor (an entity) stands, on level 0.
pub const OUTPOST_REACTOR: (u16, u16) = (3, 6);

/// The ladder between the outpost's two levels.
pub const OUTPOST_LADDER: (u16, u16) = (4, 3);

/// The cable risers joining the two levels' cables.
pub const OUTPOST_RISER: (u16, u16) = (9, 7);

/// The outpost's levels: −1 and 0.
pub fn outpost_levels() -> Levels {
    let mut top = sealed_room();
    for &(x, y) in &OUTPOST_PORTS {
        set(&mut top, x, y, TileKind::Airlock);
    }
    set(&mut top, 1, 5, TileKind::Cable);
    for y in 3..=8 {
        set(&mut top, 2, y, TileKind::Cable);
    }
    for x in 3..=9 {
        set(&mut top, x, 8, TileKind::Cable);
    }
    // A wall light on the north wall over (2, 1), fed by the cable run up
    // to (2, 2).
    set(&mut top, 2, 2, TileKind::Cable);
    hang_light(&mut top, 2, 1);
    let mut lower = sealed_room();
    for y in 4..=7 {
        set(&mut lower, 10, y, TileKind::Cable);
    }
    set(&mut lower, 10, 3, TileKind::Cable);
    set(&mut lower, 10, 2, TileKind::Cable);
    hang_light(&mut lower, 10, 1);
    for map in [&mut top, &mut lower] {
        let (lx, ly) = OUTPOST_LADDER;
        set(map, lx, ly, TileKind::Ladder);
        let (rx, ry) = OUTPOST_RISER;
        set(map, rx, ry, TileKind::CableRiser);
    }
    Levels::from_levels(-1, vec![Level::new(lower), Level::new(top)])
        .expect("both outpost levels have one size")
}

/// One level of the outpost: Wall round the edge, Floor inside, a subfloor
/// under every tile, Space underneath the map.
fn sealed_room() -> TileMap {
    let (w, h) = (OUTPOST_WIDTH, OUTPOST_HEIGHT);
    let mut map = TileMap::filled(w, h, TileKind::Floor);
    map.set_underlay(Underlay::Space);
    for y in 0..h {
        for x in 0..w {
            if x == 0 || y == 0 || x == w - 1 || y == h - 1 {
                set(&mut map, x, y, TileKind::Wall);
            }
            let _ = map.set_subfloor(x, y, true);
        }
    }
    map
}

/// A wall light on the north wall, over `(x, y)`.
fn hang_light(map: &mut TileMap, x: u16, y: u16) {
    let light = crate::game::world::Fixture::new(crate::game::world::FixtureKind::WallLight);
    map.set_fixture((x, y, crate::game::world::Heading::N), Some(light))
        .expect("outpost lights are inside its map");
}

fn set(map: &mut TileMap, x: u16, y: u16, kind: TileKind) {
    map.set_tile(x, y, kind)
        .expect("outpost tiles are inside its map");
}

#[cfg(test)]
mod tests;
