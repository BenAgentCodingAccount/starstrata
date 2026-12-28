//! The demo shuttle: a small ship docked at the end of the station's docking bridge.

use super::plan::Plan;
use super::station::mount;
use crate::game::grid::GridTransform;
use crate::game::world::{Heading, TileKind, TileMap, Underlay};

/// Where the demo shuttle starts: docked at the end of the station's docking bridge, its
/// own airlock ([`SHUTTLE_PORT`]) on the tile just east of [`STATION_PORT`]. Its nose
/// (local -y) points up the screen.
pub const SHUTTLE_TRANSFORM: GridTransform =
    GridTransform::at_tile(STATION_PORT.0 as i64 - 1, 82, 0);

/// How much space the shuttle's map has round its hull on every side: room
/// to go outside, and to build on the hull.
pub const SHUTTLE_MARGIN: u16 = 2;

/// The station's docking port (its airlock) the shuttle starts at.
pub const STATION_PORT: (u16, u16) = super::pier::END_PORT;

/// The shuttle's docking port (its airlock), in shuttle coordinates.
pub const SHUTTLE_PORT: (u16, u16) = (2, 8);

/// The shuttle's map in tiles: its hull (11 by 16) and the margin.
pub const SHUTTLE_WIDTH: u16 = 11 + 2 * SHUTTLE_MARGIN;
/// The shuttle's map in tiles.
pub const SHUTTLE_HEIGHT: u16 = 16 + 2 * SHUTTLE_MARGIN;

/// The demo shuttle's reactors (entities) side by side in its engine room, in
/// shuttle tile coordinates: enough for its engines, its mining and all its sensors at once.
pub const SHUTTLE_REACTORS: [(u16, u16); 4] = [(3, 15), (5, 15), (7, 15), (9, 15)];

/// The demo shuttle's helm, at its nose, in shuttle tile coordinates. The
/// pilot stands on the tile below it, facing up.
pub const SHUTTLE_HELM: (u16, u16) = (7, 3);

/// The mining modules on the shuttle's nose, either side of the cockpit's
/// windows; their ore comes out in the cockpit's corners.
pub const SHUTTLE_MINING: [(TileKind, (u16, u16)); 2] = [
    (TileKind::MiningModule, (3, 1)),
    (TileKind::MiningModule, (11, 1)),
];

/// The engines on the shuttle's stern, between its sensors: enough for full
/// speed, with a little to spare for more weight.
pub const SHUTTLE_ENGINES: [(TileKind, (u16, u16)); 4] = [
    (TileKind::Engine, (5, 18)),
    (TileKind::Engine, (6, 18)),
    (TileKind::Engine, (8, 18)),
    (TileKind::Engine, (9, 18)),
];

/// The sensors on the shuttle's stern, one of each kind.
pub const SHUTTLE_SENSORS: [(TileKind, (u16, u16)); 3] = [
    (TileKind::Telescope, (4, 18)),
    (TileKind::PassiveRadar, (7, 18)),
    (TileKind::ActiveRadar, (10, 18)),
];

/// The shuttle, nose up (the plan legend is in [`super::plan`]): a cockpit
/// behind the nose windows (the helm, the sensor console, two storage
/// units), the cabin with the airlock on its west side (its docking port, in
/// a chamber behind a door, so going outside doesn't empty the cabin) and
/// windows on its east between two lockers, a mess table, an air intake and an air
/// vent, and the engine room behind a door: the reactors, three battery banks its own air supply and an oxygen generator to fill tanks.
/// Each compartment has a cable run round its walls, joined
/// through the doorway and the walls, with wall lights over it. The run reaches the
/// port, so a cable beside the station's port joins the two networks.
pub const SHUTTLE_PLAN: Plan = Plan {
    origin: (SHUTTLE_MARGIN, SHUTTLE_MARGIN),
    rows: &[
        "###ooooo###",
        "#=^==H.U^=#",
        "#=S.....S=#",
        "#=========#",
        "#####=#####",
        "#=^%====^<#",
        "A=.+.....=o",
        "#=.#..TT.=o",
        "#%##..TTS=o",
        "#VG=v===v<#",
        "####%+#####",
        "#=L^===^==#",
        "#g.......P#",
        "#........=#",
        "#P=v===v=P#",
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
    super::plan::lay_air_pipes(&mut map);
    mount(&mut map, &SHUTTLE_MINING, Heading::N);
    mount(&mut map, &SHUTTLE_SENSORS, Heading::S);
    mount(&mut map, &SHUTTLE_ENGINES, Heading::S);
    super::paint::paint_shuttle(&mut map);
    map
}
