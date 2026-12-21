//! The demo derelict: a dead ship south-east of the station, for the
//! shuttle to fly to, dock with and salvage (`docs/design/grids.md`).
//!
//! One level, three rooms west to east (the plan is [`DERELICT_PLAN`]):
//! - the breached store, sealed behind a closed door: a hole in its hull
//!   ([`DERELICT_BREACH`]) lets its air out, and its storage holds the best
//!   salvage (fuel, a taser and its cell, machine parts);
//! - the engine room, with a reactor out of fuel (so the ship is dark until
//!   someone refuels it) and an armed raider waiting
//!   ([`crate::game::ai::raiders`]): it closes in once a dock joins it to
//!   anyone of another side;
//! - the hold, behind the port ([`DERELICT_PORT`], an airlock on the east
//!   side, where the shuttle docks unturned, as at the station), with EVA
//!   gear in its storage for the breached store.
//!
//! Neutral: nobody's, so nothing on it is mended by itself
//! (`crate::game::structure_damage::auto` mends the player's grids only).

use super::plan::Plan;
use crate::game::grid::GridTransform;
use crate::game::world::{TileKind, TileMap, Underlay};

/// The derelict's size in tiles.
pub const DERELICT_WIDTH: u16 = 16;
/// The derelict's size in tiles.
pub const DERELICT_HEIGHT: u16 = 11;

/// Where the derelict drifts, still: south-east of the station (whose hull
/// ends at x 116 and y 108), clear of the shuttle and the outpost,
/// unturned, on world level 0.
pub const DERELICT_TRANSFORM: GridTransform = GridTransform::at_tile(128, 118, 0);

/// Its port (an airlock), on its east side.
pub const DERELICT_PORT: (u16, u16) = (15, 5);

/// The hole in the breached store's hull: open to space.
pub const DERELICT_BREACH: (u16, u16) = (0, 7);

/// The breached store's floor, `(min, max)` corners inclusive: vacuum
/// from the start, its air long gone through the breach.
pub const DERELICT_STORE: ((u16, u16), (u16, u16)) = ((1, 1), (3, 9));

/// Where its reactor (an entity, out of fuel) stands: the engine room.
pub const DERELICT_REACTOR: (u16, u16) = (7, 5);

/// Where its raider waits: the engine room.
pub const DERELICT_RAIDER: (u16, u16) = (6, 7);

/// The derelict (the plan legend is in [`super::plan`]): the breached store
/// west (dark, no cable), the engine room, the hold and the port east. The
/// doors between them start closed.
pub const DERELICT_PLAN: Plan = Plan {
    origin: (0, 0),
    rows: &[
        "################",
        "#...#=^===#=^==#",
        "#...#=...=#=..=#",
        "#S..#=...=#=.S=#",
        "#S..#=...=#=.S=#",
        "#...+=...=+=...A",
        "#...#=...=#=..=#",
        "#...#=...=#=.T=#",
        "#...#=...=#=..=#",
        "#...#=====#====#",
        "################",
    ],
};

/// What the derelict's storage holds: `(x, y, item kind, count)`.
pub const DERELICT_LOOT: [(u16, u16, u16, u16); 10] = [
    // The breached store: fuel, a taser and a spare cell, machine parts.
    (1, 3, 95, 2), // Fuel Canister x2
    (1, 3, 6, 5),  // Machine Parts x5
    (1, 4, 86, 1), // Taser
    (1, 4, 89, 1), // Weapon Cell
    // The hold: EVA gear for two, to go into the breached store.
    (13, 3, 27, 1), // EVA Suit
    (13, 3, 28, 1), // EVA Helmet
    (13, 3, 22, 1), // Oxygen Tank
    (13, 4, 27, 1),
    (13, 4, 28, 1),
    (13, 4, 22, 1),
];

/// The derelict's tiles, in its own coordinates, breach and all.
pub fn build_derelict() -> TileMap {
    let mut map = TileMap::filled(DERELICT_WIDTH, DERELICT_HEIGHT, TileKind::Floor);
    map.set_underlay(Underlay::Space);
    DERELICT_PLAN.draw(&mut map);
    let (x, y) = DERELICT_BREACH;
    map.set_tile(x, y, TileKind::Space)
        .expect("the breach is on the map");
    map
}
