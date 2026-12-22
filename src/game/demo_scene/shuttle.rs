//! The demo shuttle: a small ship docked to the station's airlock.

use super::plan::Plan;
use crate::game::grid::GridTransform;
use crate::game::world::{TileKind, TileMap, Underlay};

/// Where the demo shuttle starts: docked to the station's airlock, its own
/// airlock ([`SHUTTLE_PORT`]) on the tile just east of the station's (116, 90). Its nose
/// (local -y) points up the screen.
pub const SHUTTLE_TRANSFORM: GridTransform = GridTransform::at_tile(115, 82, 0);

/// How much space the shuttle's map has round its hull on every side: room
/// to go outside, and to build on the hull.
pub const SHUTTLE_MARGIN: u16 = 2;

/// The station's docking port (its airlock).
pub const STATION_PORT: (u16, u16) = (116, 90);

/// The shuttle's docking port (its airlock), in shuttle coordinates.
pub const SHUTTLE_PORT: (u16, u16) = (2, 8);

/// The shuttle's map in tiles: its hull (11 by 15) and the margin.
pub const SHUTTLE_WIDTH: u16 = 11 + 2 * SHUTTLE_MARGIN;
/// The shuttle's map in tiles.
pub const SHUTTLE_HEIGHT: u16 = 15 + 2 * SHUTTLE_MARGIN;

/// The demo shuttle's reactor (an entity) in its engine room, in shuttle
/// tile coordinates.
pub const SHUTTLE_REACTOR: (u16, u16) = (4, 14);

/// The demo shuttle's helm, at its nose, in shuttle tile coordinates. The
/// pilot stands on the tile below it, facing up.
pub const SHUTTLE_HELM: (u16, u16) = (7, 3);

/// The shuttle, nose up (the plan legend is in [`super::plan`]): a cockpit
/// behind the nose windows, the cabin with the airlock on its west side (its
/// docking port, in a chamber behind a door, so going outside doesn't empty
/// the cabin) and windows on its east between two lockers, and the engine room with the
/// reactor. Each compartment has a cable run round its walls, joined
/// through the doorways, with wall lights over it. The run reaches the
/// port, so a cable beside the station's port joins the two networks.
pub const SHUTTLE_PLAN: Plan = Plan {
    origin: (SHUTTLE_MARGIN, SHUTTLE_MARGIN),
    rows: &[
        "###ooooo###",
        "#=^==H==^=#",
        "#=.......=#",
        "#=========#",
        "#####=#####",
        "#=^%====^<#",
        "A=.+...S.=o",
        "#=.#..TT.=o",
        "#%##.....=o",
        "#==v===v=<#",
        "#####=#####",
        "#===^=====#",
        "#=.......=#",
        "#=======v=#",
        "###########",
    ],
};

/// Build the demo shuttle's tiles, in its own coordinates: Space all round
/// the hull.
pub fn build_demo_shuttle() -> TileMap {
    let mut map = TileMap::filled(SHUTTLE_WIDTH, SHUTTLE_HEIGHT, TileKind::Space);
    map.set_underlay(Underlay::Space);
    for y in 0..SHUTTLE_HEIGHT {
        for x in 0..SHUTTLE_WIDTH {
            let _ = map.set_subfloor(x, y, false);
        }
    }
    SHUTTLE_PLAN.draw(&mut map);
    map
}
