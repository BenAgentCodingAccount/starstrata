//! The demo station's base level (level 0): its floor plan and the reactor
//! in engineering. The decks above and below are in
//! [`crate::game::demo_levels`].

use super::plan::Plan;
use crate::game::world::{Heading, TileKind, TileMap, Underlay};

/// Station bounds (its hull, corners inclusive), for camera fitting and
/// filling it with air.
pub const STATION_MIN_X: u16 = 36;
/// Station bounds.
pub const STATION_MAX_X: u16 = 116;
/// Station bounds.
pub const STATION_MIN_Y: u16 = 72;
/// Station bounds.
pub const STATION_MAX_Y: u16 = 108;

/// Engineering's reactor (an entity), on level 0. The reactor hall below
/// (level −1, [`crate::game::demo_levels::HALL_REACTORS`]) feeds the same
/// network through the cable riser at (113, 79).
pub const STATION_REACTOR: (u16, u16) = (103, 83);

/// Engineering's fabricator, on level 0.
pub const STATION_FABRICATOR: (u16, u16) = (102, 80);

/// The telescope the station starts with, outside engineering's north wall.
pub const STATION_TELESCOPE: (u16, u16) = (96, 71);

/// The station's level 0 (the plan legend is in [`super::plan`]).
///
/// A corridor runs east and west (y 88..=92) to the airlock at (116, 90),
/// with four rooms north of it and four south. At its west end a door leads
/// into an airlock chamber (x 37..=38), whose airlock at (36, 90) opens to
/// space: the way out for a spacewalk. The rooms:
///
/// - **North, west to east:** medbay (two medical beds with an IV stand
///   between them, a sleeper and a body scanner on its north wall's
///   cable run, an operating table, stocked storage units), galley, crew quarters (bunks at the
///   crew's homes, lockers on the north wall, a mess table, the stairs up at (70, 84) set by
///   `demo_levels`), engineering (three machines on one line, the fabricator, the reactor,
///   the riser down to the reactor hall, the ladder at (112, 84)).
/// - **South, west to east:** hydroponics, command (behind its door; the sensor console),
///   storage (a rack of storage units, a recharger in the corner), the
///   refinery (sealed behind its door, six scrubbers round the refinery to
///   take in its fumes, lockers on its south wall).
///
/// Every room has a cable run round its walls, fed from the corridor's two
/// cable runs through its doorway (the doors' rooms through the lights on
/// their walls, which join the networks either side). Wall lights hang
/// over those runs, so the whole level is lit to at least level 7 and every
/// light is powered (`tests.rs`). Windows look out of the hull.
pub const STATION_PLAN: Plan = Plan {
    origin: (STATION_MIN_X, STATION_MIN_Y),
    rows: &[
        "####oooo###ooo######oooooo##################oooooooo#############################",
        "#==^=====^=======#=^=======^#==^k=k=k=^=k=k^==========#==^======^======^========#",
        "#[.......Z..Q..M=#[.SSSSSS.=#[.b...b...b...b...b.....=#[.......................]#",
        "#=.BiB.........V=#=........=#=.......................=#=.......................=#",
        "o=.............G=#=........=#=.......................=#=...M.......M.......M...=#",
        "o=..............]#=.TTTTTT.=#=.......................=#=...=================...=#",
        "o=S.............=#=.TTTTTT.=#=.......................=#=...........=...........=#",
        "o=..............=#=........=#=............TTTTTTT....=#=...........=.........R==#",
        "o=S....TTTT.X...=#=........=#=............TTTTTTT....]#=..........F=...........=#",
        "o=.....TTTT.....=#=.TTTTTT.=#=............TTTTTTT....=#=...........=...........=#",
        "o=S.............=#=.TTTTTT.=#=.......................=#=...........=...........=#",
        "o=..............=#=........=#=V......................=#=.......................=#",
        "#=..............=#=........=#=G......................=#=...........=...........=#",
        "#=..............=#=........=#=.....................R.=#=...........=...........=#",
        "#====v=======v===#=====v====#=====v=======v=====v=====#=====v=======v=====v=====#",
        "#########=############=##################=#########################=#############",
        "#=^%^=========^=========^=========^=========^=========^=========^=========^===..#",
        "#=.#.V........................V.................................................#",
        "A=.+............................................................................A",
        "#=.#.G....................................................V.....................#",
        "#==%===============v=========v=========v=========v=========v=========v=======v..#",
        "#########=############=##################=#########################+#############",
        "#==^======^====^=#==^=======#==^======^======^========#==^======^======^========#",
        "#[..............=#=........=#[......................C]#=...........=...........=#",
        "#=..............=#=........=#=V......................=#=.........V.=.V.........=#",
        "o=.pppppppppppp.=#=........=#=G......................=#=.......=========.......=#",
        "o=..............=#=........=#=.......................=#=.......V.V.N.V.V.......=#",
        "o=..............=#=..TTTT..=#=.......................=#=.......................=#",
        "o=.pppppppppppp.=#=..TTTT..=#=..SSSSSSSSSSSSSSSSSSS..=#=.......................=#",
        "o=..............=#=........=#=.......................=#=.......................=#",
        "o=..............=#[........=#=.......................=#[.......................]#",
        "o=.pppppppppppp.=#=........=#=.......................=#=.......................=#",
        "o=..............=#=........]#=.......................=#=.......................=#",
        "#=..............=#=........=#=.......................=#=.......................=#",
        "#=..............=#=.M...U..=#=.......................=#=.......................=#",
        "#=====v======v===#==========#=====v======v======v=====#KK=========KvK=========KK#",
        "###################oooooooo###############################oooooooo####oooooooo###",
    ],
};

/// Build the demo station's level 0 into `tile_map`: Space everywhere
/// outside the hull (the map-wide underlay is Space too), then the plan.
pub fn build_demo_station(tile_map: &mut TileMap) {
    tile_map.set_underlay(Underlay::Space);
    for y in 0..tile_map.height() {
        for x in 0..tile_map.width() {
            let _ = tile_map.set_tile(x, y, TileKind::Space);
            let _ = tile_map.set_subfloor(x, y, false);
        }
    }
    STATION_PLAN.draw(tile_map);
    let (x, y) = STATION_TELESCOPE;
    let _ = tile_map.set_tile(x, y, TileKind::Telescope);
    let _ = tile_map.set_heading(x, y, Heading::N);
}
