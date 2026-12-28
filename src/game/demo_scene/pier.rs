//! The docking bridge: the station's corridor carried on east, with a dock
//! for a ship on its north side, one on its south side and one at its end,
//! each with room for the shuttle, and a suit room to go outside from
//! whatever is docked.

use super::plan::Plan;
use super::station::STATION_MAX_X;

/// The dock at its end, where the shuttle starts.
pub const END_PORT: (u16, u16) = (STATION_MAX_X, 90);
/// The dock on its north side: the shuttle lies there with its nose west.
pub const NORTH_PORT: (u16, u16) = (130, 88);
/// The dock on its south side: the shuttle lies there with its nose east.
pub const SOUTH_PORT: (u16, u16) = (135, 92);

/// The bridge, from the door in the corridor's east wall, (116, 90).
///
/// The corridor's two cable runs go on along it, joined at x 133 and 138.
/// They keep clear of the tile inside each dock, so a docked ship's network
/// stays its own.
pub const PIER_PLAN: Plan = Plan {
    origin: (116, 88),
    rows: &[
        "###ooo##ooo###A###ooo#ooo##",
        "%=^=========^=.======^==..#",
        "+.......V...G....=....=...A",
        "%=======v========v=.====..#",
        "####%+%##ooo##ooo##A##ooo##",
    ],
};

/// The bridge's suit room, on its south side, behind the door
/// at (121, 92): three lockers, two of them with a suit in
/// ([`super::STOCK`]), and an automatic airlock
/// ([`super::airlock::EVA_ROOM`]) at (119, 94). That opens west, into the
/// two tiles between the room and the station's hull, where no ship fits:
/// the way out is always free.
pub const EVA_PLAN: Plan = Plan {
    origin: (119, 93),
    rows: &[
        "#=.=#", //
        "A=.=#", //
        "#>.G#", //
        "#>.=#", //
        "#>v=#", //
        "#####", //
    ],
};
