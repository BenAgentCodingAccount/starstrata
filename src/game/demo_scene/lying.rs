//! What lies out in the open when the game starts, each where it is used:
//! one of every gun on the armoury's tables, tools in engineering, building
//! materials in storage, food in the galley, first aid in the medbay, the
//! captain's laser on display in command, and two guns aboard the shuttle.
//! Each lies on a stockpile that takes it ([`super::STATION_STOCKPILES`]),
//! so nobody tidies it away.

/// The station's level 0: `(x, y, item kind, count)`.
pub const LYING: [(u16, u16, u16, u16); 21] = [
    // Engineering's floor.
    (77, 100, 1, 1),  // Wrench
    (78, 100, 24, 1), // Screwdriver
    (79, 100, 82, 1), // Crowbar
    (80, 100, 83, 1), // Welding Tool
    // Storage's floor.
    (103, 99, 4, 20), // Steel Sheet x20
    (105, 99, 5, 10), // Cable Coil x10
    (107, 99, 6, 3),  // Machine Parts x3
    // The galley's and the medbay's tables.
    (77, 81, 2, 1),   // Ration
    (78, 85, 2, 1),   // Ration
    (100, 85, 54, 1), // First-Aid Kit
    (101, 85, 61, 1), // Health Analyzer
    (102, 85, 53, 5), // Gauze x5
    // The armoury's tables.
    (111, 81, 106, 1), // Rifle
    (112, 81, 107, 1), // Laser Rifle
    (113, 81, 108, 1), // Shotgun
    (111, 82, 109, 1), // Submachine Gun
    (112, 82, 85, 1),  // Pistol
    (113, 82, 86, 1),  // Taser
    (111, 84, 111, 1), // Plasma Cutter
    (112, 84, 87, 1),  // Foam Dart Gun
    // Command's table.
    (70, 99, 110, 1), // Antique Laser
];

/// The shuttle's mess table, in its own coordinates.
pub const LYING_ON_SHUTTLE: [(u16, u16, u16, u16); 2] = [
    (8, 9, 106, 1), // Rifle
    (9, 9, 108, 1), // Shotgun
];
