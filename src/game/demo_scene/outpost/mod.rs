//! The demo outpost: a second station, anchored out in space east of the
//! main one, for a ship to fly to and dock with (`docs/design/grids.md`).
//!
//! Two levels, each one sealed room the size of the map ([`OUTPOST_TOP`]
//! and [`OUTPOST_LOWER`]): a ladder and a cable riser join them, and one
//! reactor on level 0 powers the wall lights of both.

use super::plan::Plan;
use super::slant_hull;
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
pub const OUTPOST_TRANSFORM: GridTransform = GridTransform::at_tile(182, 85, 0);

/// The outpost's ports, on level 0: west (a ship docks there turned half
/// round) and east (a ship docks there unturned, like at the station).
pub const OUTPOST_PORTS: [(u16, u16); 2] = [(0, 5), (13, 5)];

/// Where the outpost's reactor (an entity) stands, on level 0.
pub const OUTPOST_REACTOR: (u16, u16) = (3, 6);

/// The ladder between the outpost's two levels.
pub const OUTPOST_LADDER: (u16, u16) = (4, 3);

/// The cable risers joining the two levels' cables.
pub const OUTPOST_RISER: (u16, u16) = (9, 7);

/// Level 0 (the plan legend is in [`super::plan`]): its two ports (`A`),
/// windows north, the ladder down, the riser, a table and storage units.
/// The reactor stands on the floor at [`OUTPOST_REACTOR`], beside the cable
/// run round the walls.
pub const OUTPOST_TOP: Plan = Plan {
    origin: (0, 0),
    rows: &[
        "####oooooo####",
        "#=^========^=#",
        "#=..........=#",
        "#=..h.....SS=#",
        "#=..........=#",
        "A=.....TT...=A",
        "#==....TT...]#",
        "#=.......R..=#",
        "#=.......=..=#",
        "#=====v======#",
        "##############",
    ],
};

/// Level −1: quarters, with a bunk and a locker, and storage units.
pub const OUTPOST_LOWER: Plan = Plan {
    origin: (0, 0),
    rows: &[
        "##############",
        "#==^======^==#",
        "#=..........=#",
        "#=..h.....b.<#",
        "#=..........=#",
        "#=..........=#",
        "#[.SSS......=#",
        "#=.......R..=#",
        "#=.......=..=#",
        "#=====v======#",
        "##############",
    ],
};

/// The outpost's levels: −1 and 0.
pub fn outpost_levels() -> Levels {
    let level = |plan: &Plan| {
        let mut map = TileMap::filled(OUTPOST_WIDTH, OUTPOST_HEIGHT, TileKind::Floor);
        map.set_underlay(Underlay::Space);
        plan.draw(&mut map);
        slant_hull(&mut map);
        Level::new(map)
    };
    Levels::from_levels(-1, vec![level(&OUTPOST_LOWER), level(&OUTPOST_TOP)])
        .expect("both outpost levels have one size")
}

#[cfg(test)]
mod tests;
