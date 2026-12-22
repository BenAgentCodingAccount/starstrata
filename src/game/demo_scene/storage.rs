//! The demo's stocked storage units: rations, batteries, reactor fuel, two sets of EVA
//! gear and a first stock of medicine start inside the storage room's
//! units (y = 100), not on its floor. The medbay's three units (x = 38)
//! hold two of each medkit, a bottle of every reagent, empty syringes,
//! blood bags of every type with extra O-, and the surgical kit
//! (`docs/design/medical.md`, decision 25). Every other level with storage
//! (the galley's, the reactor hall's, the shuttle's, the outpost's) gets a
//! first-aid kit ([`first_aid_elsewhere`]).

use bevy_ecs::world::World;

use crate::game::defs::Defs;
use crate::game::equipment::Contents;
use crate::game::spawn_with_id;
use crate::game::storage::unit_at;
use crate::game::world::Position;

/// `(x, y, item kind, count)` of each stack, in the unit on that tile.
/// A unit named twice holds each stack, in this order.
pub const STOCK: [(u16, u16, u16, u16); 86] = [
    (70, 100, 2, 3), // Ration x3
    (75, 100, 2, 2), // Ration x2
    (80, 100, 3, 1), // Battery x1
    (85, 100, 3, 2), // Battery x2
    // Reactor fuel: 36 canisters, two for each of the station's
    // 18 reactors, which all run low together; each lasts one 20 minutes.
    (70, 100, 95, 4), // Fuel Canister x4
    (70, 100, 95, 4), // Fuel Canister x4
    (70, 100, 95, 4), // Fuel Canister x4
    (70, 100, 95, 4), // Fuel Canister x4
    (75, 100, 95, 4), // Fuel Canister x4
    (75, 100, 95, 4), // Fuel Canister x4
    (75, 100, 95, 4), // Fuel Canister x4
    (75, 100, 95, 4), // Fuel Canister x4
    (75, 100, 95, 4), // Fuel Canister x4
    // Two sets of EVA gear: suit, helmet, oxygen tank and gas mask.
    (84, 100, 27, 1),
    (84, 100, 28, 1),
    (84, 100, 22, 1),
    (84, 100, 12, 1),
    (86, 100, 27, 1),
    (86, 100, 28, 1),
    (86, 100, 22, 1),
    (86, 100, 12, 1),
    // Security gear.
    (85, 100, 8, 1),   // Armour Vest
    (85, 100, 84, 1),  // Security Helmet
    (85, 100, 85, 1),  // Pistol
    (85, 100, 88, 1),  // Pistol Magazine
    (85, 100, 88, 1),  // Pistol Magazine
    (85, 100, 92, 1),  // Ammo Box
    (85, 100, 86, 1),  // Taser
    (85, 100, 89, 1),  // Weapon Cell
    (85, 100, 87, 1),  // Foam Dart Gun
    (85, 100, 91, 12), // Foam Dart x12
    // Medicine: pills, syringes, bottles and medipens.
    (80, 100, 29, 5), // Bicaridine Pill x5
    (80, 100, 30, 5), // Kelotane Pill x5
    (80, 100, 31, 5), // Dylovene Pill x5
    (80, 100, 34, 1), // Syringe
    (80, 100, 35, 1), // Bicaridine Bottle
    (80, 100, 47, 1), // Epinephrine Medipen
    (75, 100, 32, 5), // Dexalin Pill x5
    (75, 100, 33, 5), // Tricordrazine Pill x5
    (75, 100, 34, 1), // Syringe
    (75, 100, 42, 1), // Saline-Glucose Bottle
    (75, 100, 43, 1), // Coagulant Bottle
    (75, 100, 48, 1), // Inaprovaline Medipen
    (70, 100, 54, 1), // First-Aid Kit
    (85, 100, 59, 1), // Advanced Kit
    // The medbay.
    (38, 78, 54, 1), // Two of each medkit: first-aid, brute, burn, toxin, oxygen, advanced, pouch
    (38, 78, 54, 1),
    (38, 78, 55, 1),
    (38, 78, 55, 1),
    (38, 78, 56, 1),
    (38, 78, 56, 1),
    (38, 78, 57, 1),
    (38, 78, 57, 1),
    (38, 78, 58, 1),
    (38, 78, 58, 1),
    (38, 78, 59, 1),
    (38, 78, 59, 1),
    (38, 78, 60, 1),
    (38, 78, 60, 1),
    (38, 80, 35, 1), // A bottle of every reagent
    (38, 80, 36, 1),
    (38, 80, 37, 1),
    (38, 80, 38, 1),
    (38, 80, 39, 1),
    (38, 80, 40, 1),
    (38, 80, 41, 1),
    (38, 80, 42, 1),
    (38, 80, 43, 1),
    (38, 80, 44, 1),
    (38, 80, 45, 1),
    (38, 80, 46, 1),
    (38, 80, 34, 1), // Empty syringes
    (38, 80, 34, 1),
    (38, 80, 34, 1),
    (38, 82, 62, 1), // A blood bag of every type
    (38, 82, 63, 1),
    (38, 82, 64, 1),
    (38, 82, 65, 1),
    (38, 82, 66, 1),
    (38, 82, 67, 1),
    (38, 82, 68, 1),
    (38, 82, 69, 1),
    (38, 82, 62, 1), // Extra O-
    (38, 82, 62, 1),
    (38, 82, 75, 1), // Surgical Kit
    (56, 74, 54, 1), // The galley's First-Aid Kit
];

/// Put [`STOCK`] into the station's storage units (spawned first, by
/// [`crate::game::storage::spawn_units`]). A tile with no unit gets its
/// stack on the floor instead.
pub fn stock_storage(world: &mut World) {
    for (x, y, kind, count) in STOCK {
        put_in(world, Position::primary(x, y), kind, count);
    }
    first_aid_elsewhere(world);
}

/// A first-aid kit in the first Storage tile (by place) of every level of every
/// grid but the station's level 0 (stocked by [`STOCK`]).
fn first_aid_elsewhere(world: &mut World) {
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

/// Put `count` of item `kind` (a kit filled) in the unit at `at`, or on
/// its floor when it has none.
fn put_in(world: &mut World, at: Position, kind: u16, count: u16) {
    {
        let item = world.resource::<Defs>().new_item(kind, count);
        match unit_at(world, at) {
            Some(unit) => {
                let stack = spawn_with_id(world, item);
                crate::game::equipment::kit::fill_kit(world, stack);
                let mut held = world
                    .get::<Contents>(unit)
                    .map_or(Vec::new(), |c| c.0.clone());
                held.push(stack);
                world.entity_mut(unit).insert(Contents(held));
            }
            None => {
                spawn_with_id(world, (at, item));
            }
        }
    }
}
