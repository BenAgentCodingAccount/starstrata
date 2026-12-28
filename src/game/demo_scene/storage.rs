//! The demo's stocked storage units: rations, batteries, reactor fuel, building
//! materials, two sets of EVA gear (two more in the bridge's lockers) and a first stock of medicine start inside
//! the storage room's units (y = 95 and 97), not on its floor; spare guns,
//! armour and plenty of ammunition in the armoury's three (y = 79; the guns
//! themselves lie on its tables: [`super::LYING`]). The medbay's units
//! (x = 106) hold two of each medkit, a bottle of every reagent, empty syringes,
//! blood bags of every type with extra O-, and the surgical kit
//! (`docs/design/medical.md`, decision 25). Every other level with storage
//! (the reactor hall's, the shuttle's, the outpost's) gets a
//! first-aid kit ([`first_aid_elsewhere`]), and the shuttle ammunition for its
//! guns and fuel ([`SHUTTLE_STOCK`]).

use bevy_ecs::world::World;

use crate::game::storage::put_in;
use crate::game::world::Position;

/// `(x, y, item kind, count)` of each stack, in the unit on that tile.
/// A unit named twice holds each stack, in this order.
pub const STOCK: [(u16, u16, u16, u16); 151] = [
    // Reactor fuel: 46 canisters, two for each of the station's 23
    // reactors, which all run low together;
    // each lasts one 20 minutes at full load.
    (103, 95, 95, 4), // Fuel Canister x4
    (103, 95, 95, 4), // Fuel Canister x4
    (103, 95, 95, 4), // Fuel Canister x4
    (103, 95, 95, 4), // Fuel Canister x4
    (103, 95, 95, 4), // Fuel Canister x4
    (103, 95, 95, 4), // Fuel Canister x4
    (104, 95, 95, 4), // Fuel Canister x4
    (104, 95, 95, 4), // Fuel Canister x4
    (104, 95, 95, 4), // Fuel Canister x4
    (104, 95, 95, 4), // Fuel Canister x4
    (104, 95, 95, 4), // Fuel Canister x4
    (104, 95, 95, 2), // Fuel Canister x2
    // Food.
    (105, 95, 2, 10), // Ration x10
    (106, 95, 2, 10), // Ration x10
    (105, 95, 2, 10), // Ration x10
    (106, 95, 2, 10), // Ration x10
    // Batteries and what builders need.
    (109, 95, 3, 3),    // Battery x3
    (110, 95, 4, 20),   // Steel Sheet x20
    (110, 95, 4, 20),   // Steel Sheet x20
    (111, 95, 5, 20),   // Cable Coil x20
    (111, 95, 148, 20), // Refined Copper x20
    (112, 95, 6, 5),    // Machine Parts x5
    (112, 95, 6, 5),    // Machine Parts x5
    // Two sets of EVA gear: suit, helmet, oxygen tank and gas mask.
    (103, 97, 27, 1), // EVA Suit
    (103, 97, 28, 1), // EVA Helmet
    (103, 97, 22, 1), // Oxygen Tank
    (103, 97, 12, 1), // Gas Mask
    (104, 97, 27, 1), // EVA Suit
    (104, 97, 28, 1), // EVA Helmet
    (104, 97, 22, 1), // Oxygen Tank
    (104, 97, 12, 1), // Gas Mask
    // Two more in the docking bridge's suit room.
    (120, 95, 27, 1), // EVA Suit
    (120, 95, 28, 1), // EVA Helmet
    (120, 95, 22, 1), // Oxygen Tank
    (120, 95, 12, 1), // Gas Mask
    (120, 96, 27, 1), // EVA Suit
    (120, 96, 28, 1), // EVA Helmet
    (120, 96, 22, 1), // Oxygen Tank
    (120, 96, 12, 1), // Gas Mask
    // Medicine: pills, syringes, bottles and medipens.
    (109, 97, 29, 5), // Bicaridine Pill x5
    (109, 97, 30, 5), // Kelotane Pill x5
    (109, 97, 31, 5), // Dylovene Pill x5
    (109, 97, 32, 5), // Dexalin Pill x5
    (109, 97, 33, 5), // Tricordrazine Pill x5
    (109, 97, 34, 1), // Syringe
    (109, 97, 34, 1), // Syringe
    (109, 97, 35, 1), // Bicaridine Bottle
    (109, 97, 42, 1), // Saline-Glucose Bottle
    (109, 97, 43, 1), // Coagulant Bottle
    (109, 97, 47, 1), // Epinephrine Medipen
    (109, 97, 48, 1), // Inaprovaline Medipen
    (109, 97, 54, 1), // First-Aid Kit
    (109, 97, 59, 1), // Advanced Kit
    // The armoury's spare guns and armour.
    (111, 79, 85, 1),  // Pistol
    (111, 79, 85, 1),  // Pistol
    (111, 79, 106, 1), // Rifle
    (111, 79, 106, 1), // Rifle
    (111, 79, 108, 1), // Shotgun
    (111, 79, 108, 1), // Shotgun
    (111, 79, 109, 1), // Submachine Gun
    (111, 79, 109, 1), // Submachine Gun
    (111, 79, 8, 1),   // Armour Vest
    (111, 79, 8, 1),   // Armour Vest
    (111, 79, 84, 1),  // Security Helmet
    (111, 79, 84, 1),  // Security Helmet
    // Its magazines and power cells.
    (112, 79, 88, 1),  // Pistol Magazine
    (112, 79, 88, 1),  // Pistol Magazine
    (112, 79, 88, 1),  // Pistol Magazine
    (112, 79, 88, 1),  // Pistol Magazine
    (112, 79, 88, 1),  // Pistol Magazine
    (112, 79, 88, 1),  // Pistol Magazine
    (112, 79, 112, 1), // Rifle Magazine
    (112, 79, 112, 1), // Rifle Magazine
    (112, 79, 112, 1), // Rifle Magazine
    (112, 79, 112, 1), // Rifle Magazine
    (112, 79, 112, 1), // Rifle Magazine
    (112, 79, 112, 1), // Rifle Magazine
    (112, 79, 113, 1), // SMG Magazine
    (112, 79, 113, 1), // SMG Magazine
    (112, 79, 113, 1), // SMG Magazine
    (112, 79, 113, 1), // SMG Magazine
    (112, 79, 113, 1), // SMG Magazine
    (112, 79, 113, 1), // SMG Magazine
    (112, 79, 89, 1),  // Weapon Cell
    (112, 79, 89, 1),  // Weapon Cell
    (112, 79, 89, 1),  // Weapon Cell
    (112, 79, 89, 1),  // Weapon Cell
    (112, 79, 89, 1),  // Weapon Cell
    (112, 79, 89, 1),  // Weapon Cell
    // Its loose rounds, shells and darts.
    (113, 79, 90, 30),  // Pistol Round x30
    (113, 79, 90, 30),  // Pistol Round x30
    (113, 79, 90, 30),  // Pistol Round x30
    (113, 79, 90, 30),  // Pistol Round x30
    (113, 79, 114, 30), // Rifle Round x30
    (113, 79, 114, 30), // Rifle Round x30
    (113, 79, 114, 30), // Rifle Round x30
    (113, 79, 114, 30), // Rifle Round x30
    (113, 79, 115, 20), // Shotgun Shell x20
    (113, 79, 115, 20), // Shotgun Shell x20
    (113, 79, 115, 20), // Shotgun Shell x20
    (113, 79, 115, 20), // Shotgun Shell x20
    (113, 79, 92, 1),   // Ammo Box
    (113, 79, 92, 1),   // Ammo Box
    (113, 79, 91, 20),  // Foam Dart x20
    // The medbay.
    (106, 82, 54, 1), // Two of each medkit: first-aid, brute, burn, toxin, oxygen, advanced, pouch
    (106, 82, 54, 1),
    (106, 82, 55, 1),
    (106, 82, 55, 1),
    (106, 82, 56, 1),
    (106, 82, 56, 1),
    (106, 82, 57, 1),
    (106, 82, 57, 1),
    (106, 82, 58, 1),
    (106, 82, 58, 1),
    (106, 82, 59, 1),
    (106, 82, 59, 1),
    (106, 82, 60, 1),
    (106, 82, 60, 1),
    (106, 83, 35, 1), // A bottle of every reagent
    (106, 83, 36, 1),
    (106, 83, 37, 1),
    (106, 83, 38, 1),
    (106, 83, 39, 1),
    (106, 83, 40, 1),
    (106, 83, 41, 1),
    (106, 83, 42, 1),
    (106, 83, 43, 1),
    (106, 83, 44, 1),
    (106, 83, 45, 1),
    (106, 83, 46, 1),
    (106, 83, 34, 1), // Empty syringes
    (106, 83, 34, 1),
    (106, 83, 34, 1),
    (106, 84, 62, 1), // A blood bag of every type
    (106, 84, 63, 1),
    (106, 84, 64, 1),
    (106, 84, 65, 1),
    (106, 84, 66, 1),
    (106, 84, 67, 1),
    (106, 84, 68, 1),
    (106, 84, 69, 1),
    (106, 84, 62, 1), // Extra O-
    (106, 84, 62, 1),
    (106, 84, 75, 1), // Surgical Kit
    // The galley's First-Aid Kit, and food.
    (74, 79, 54, 1), // First-Aid Kit
    (75, 79, 2, 10), // Ration x10
    // Against fires, all over the station.
    (74, 79, 135, 1),  // Fire Extinguisher
    (75, 79, 135, 1),  // Fire Extinguisher
    (111, 79, 135, 1), // Fire Extinguisher
    (109, 95, 135, 1), // Fire Extinguisher
    (109, 95, 135, 1), // Fire Extinguisher
];

/// The shuttle's, in its own coordinates: ammunition for the guns on its
/// table, and a full load of reactor fuel.
pub const SHUTTLE_STOCK: [(u16, u16, u16, u16); 8] = [
    (4, 4, 112, 1), // Rifle Magazine
    (4, 4, 112, 1),
    (4, 4, 112, 1),
    (4, 4, 115, 20), // Shotgun Shell x20
    (4, 4, 115, 20),
    (4, 4, 114, 30), // Rifle Round x30
    (10, 4, 95, 4),  // Fuel Canister x4
    (10, 4, 95, 4),
];

/// Put [`SHUTTLE_STOCK`] into the units of the shuttle, the grid `shuttle`.
pub fn stock_shuttle(world: &mut World, shuttle: crate::game::grid::GridId) {
    for (x, y, kind, count) in SHUTTLE_STOCK {
        put_in(world, Position::new(shuttle, x, y, 0), kind, count);
    }
}

/// Put [`STOCK`] into the station's storage units (spawned first, by
/// [`crate::game::storage::spawn_units`]). A tile with no unit gets its
/// stack on the floor instead.
pub fn stock_storage(world: &mut World) {
    for (x, y, kind, count) in STOCK {
        put_in(world, Position::primary(x, y), kind, count);
    }
    safety_elsewhere(world);
}

/// A first-aid kit and a fire extinguisher in the first Storage tile (by place) of every level of every
/// grid but the station's level 0 (stocked by [`STOCK`]).
fn safety_elsewhere(world: &mut World) {
    let station = Position::primary(0, 0);
    let mut units: Vec<Position> =
        crate::game::read::with::<crate::game::equipment::StorageUnit>(world)
            .filter(|(_, unit)| unit.kind == crate::game::world::TileKind::Storage)
            .filter_map(|(e, _)| e.get::<Position>().copied())
            .filter(|p| (p.grid, p.z) != (station.grid, station.z))
            .collect();
    units.sort_unstable_by_key(|p| (p.grid.0, p.z, p.y, p.x));
    units.dedup_by_key(|p| (p.grid, p.z));
    for at in units {
        put_in(world, at, FIRST_AID_KIT, 1);
        put_in(world, at, EXTINGUISHER, 1);
    }
}

/// Stock the derelict (the grid `derelict`) with [`super::DERELICT_LOOT`].
pub fn stock_derelict(world: &mut World, derelict: crate::game::grid::GridId) {
    for (x, y, kind, count) in super::DERELICT_LOOT {
        put_in(world, Position::new(derelict, x, y, 0), kind, count);
    }
}

/// The first-aid kit's item id.
const FIRST_AID_KIT: u16 = 54;
/// The fire extinguisher's.
const EXTINGUISHER: u16 = 135;
