//! The stockpiles the station and the shuttle start with: under every pile
//! that starts on a floor, and on every storage unit, each for
//! what it holds ([`super::STOCK`]). So crew know from the first tick where
//! things go. The outpost and the derelict are not the player's: none there. The
//! lockers start empty, each for whatever someone puts in, so they get none.

use crate::game::defs::StockpileFilter::{self, All, Food, Fuel, Materials, Medical, Weapons};

/// A rectangle of tiles, corners included, and what it keeps.
type Zone = ((u16, u16), (u16, u16), StockpileFilter);

/// The station's, by level.
pub const STATION_STOCKPILES: [(i16, &[Zone]); 2] = [
    (
        0,
        &[
            // The storage room's units: north rack, then south.
            ((103, 95), (104, 95), Fuel),
            ((105, 95), (107, 95), Food),
            ((109, 95), (109, 95), Fuel), // batteries
            ((110, 95), (113, 95), Materials),
            ((103, 97), (107, 97), All), // EVA gear
            ((109, 97), (110, 97), Medical),
            ((111, 97), (113, 97), Materials),
            // The piles on its floor: steel, cable and machine parts.
            ((103, 99), (112, 100), Materials),
            // The refinery room: ore coming in and what is made of it.
            ((91, 99), (98, 100), Materials),
            // Engineering's tools.
            ((77, 100), (80, 100), All),
            // The armoury's units and tables, and the captain's laser.
            ((111, 79), (113, 79), Weapons),
            ((111, 81), (113, 82), Weapons),
            ((111, 84), (113, 84), Weapons),
            ((70, 99), (70, 99), Weapons),
            // The medbay's units and table.
            ((106, 82), (106, 85), Medical),
            ((100, 85), (102, 85), Medical),
            // The galley's row, a first-aid kit first, and its tables.
            ((74, 79), (74, 79), Medical),
            ((75, 79), (78, 79), Food),
            ((76, 81), (78, 82), Food),
            ((76, 84), (78, 85), Food),
        ],
    ),
    // The reactor hall's units, for the hall's reactors: the first holds a
    // first-aid kit.
    (
        -1,
        &[((81, 94), (81, 94), Medical), ((82, 94), (85, 94), Fuel)],
    ),
];

/// The shuttle's: ammunition and reactor fuel in the cockpit's two units,
/// medicine in the cabin's, and the guns on its table. Nothing aboard keeps
/// ore: crew unload it into the station.
pub const SHUTTLE_STOCKPILES: [Zone; 4] = [
    ((4, 4), (4, 4), Weapons),
    ((10, 4), (10, 4), Fuel),
    ((10, 10), (10, 10), Medical),
    ((8, 9), (9, 9), Weapons),
];
