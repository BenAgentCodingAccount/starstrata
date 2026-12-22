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
            // The storage room's units, west to east.
            ((68, 100), (70, 100), Fuel), // the reactor fuel
            ((71, 100), (73, 100), Food),
            ((74, 100), (75, 100), Fuel),
            ((76, 100), (79, 100), Materials),
            ((80, 100), (81, 100), Medical),
            ((82, 100), (84, 100), All), // EVA gear
            ((85, 100), (85, 100), Weapons),
            ((86, 100), (86, 100), All), // EVA gear
            // The piles on its floor: steel, cable and machine parts.
            ((69, 105), (81, 106), Materials),
            // The refinery room: ore coming in and what is made of it.
            ((96, 103), (110, 104), Materials),
            // The wrench and the ration left in the corridor.
            ((70, 90), (70, 90), All),
            ((110, 90), (110, 90), Food),
            // The medbay's three units, and the galley's row: its first-aid
            // kit, then food.
            ((38, 78), (38, 78), Medical),
            ((38, 80), (38, 80), Medical),
            ((38, 82), (38, 82), Medical),
            ((56, 74), (56, 74), Medical),
            ((57, 74), (61, 74), Food),
        ],
    ),
    // The reactor hall's units, for the hall's reactors: the first holds a
    // first-aid kit.
    (
        -1,
        &[((96, 76), (96, 76), Medical), ((97, 76), (100, 76), Fuel)],
    ),
];

/// The shuttle's one unit, which holds its first-aid kit.
pub const SHUTTLE_STOCKPILES: [Zone; 1] = [((9, 8), (9, 8), Medical)];
