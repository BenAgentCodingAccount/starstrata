//! The demo shuttle: a small ship docked to the station's airlock.

use super::plan::Plan;
use crate::game::grid::GridTransform;
use crate::game::world::{TileKind, TileMap, Underlay};

/// Where the demo shuttle starts: docked to the station's airlock, its own
/// airlock (0, 6) on the tile just east of the station's (116, 90). Its nose
/// (local -y) points up the screen.
pub const SHUTTLE_TRANSFORM: GridTransform = GridTransform::at_tile(117, 84, 0);

/// The station's docking port (its airlock).
pub const STATION_PORT: (u16, u16) = (116, 90);

/// The shuttle's docking port (its airlock), in shuttle coordinates.
pub const SHUTTLE_PORT: (u16, u16) = (0, 6);

/// Demo shuttle size in tiles.
pub const SHUTTLE_WIDTH: u16 = 11;
/// Demo shuttle size in tiles.
pub const SHUTTLE_HEIGHT: u16 = 15;

/// The demo shuttle's reactor (an entity) in its engine room, in shuttle
/// tile coordinates.
pub const SHUTTLE_REACTOR: (u16, u16) = (2, 12);

/// The demo shuttle's helm, at its nose, in shuttle tile coordinates. The
/// pilot stands on the tile below it, facing up.
pub const SHUTTLE_HELM: (u16, u16) = (5, 1);

/// The shuttle, nose up (the plan legend is in [`super::plan`]): a cockpit
/// behind the nose windows, the cabin with the airlock on its west side (its
/// docking port) and windows on its east, and the engine room with the
/// reactor. Each compartment has a cable run round its walls, joined
/// through the doorways, with wall lights over it. The run reaches the
/// port, so a cable beside the station's port joins the two networks.
pub const SHUTTLE_PLAN: Plan = Plan {
    origin: (0, 0),
    rows: &[
        "###ooooo###",
        "#=^==H==^=#",
        "#=.......=#",
        "#=========#",
        "#####=#####",
        "#=^=====^=#",
        "A=.....Sk=o",
        "#=.TT....=o",
        "#=......k=o",
        "#==v===v==#",
        "#####=#####",
        "#===^=====#",
        "#=.......=#",
        "#=======v=#",
        "###########",
    ],
};

/// Build the demo shuttle's tiles, in its own coordinates.
pub fn build_demo_shuttle() -> TileMap {
    let mut map = TileMap::filled(SHUTTLE_WIDTH, SHUTTLE_HEIGHT, TileKind::Floor);
    map.set_underlay(Underlay::Space);
    SHUTTLE_PLAN.draw(&mut map);
    map
}
