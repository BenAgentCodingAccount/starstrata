//! The demo station's stocked storage units: rations, batteries, two
//! sets of EVA gear and a first stock of medicine start inside the storage
//! room's units (y = 100), not on its floor. (The medbay is stocked in
//! medical phase 5.)

use bevy_ecs::world::World;

use crate::game::defs::Defs;
use crate::game::equipment::Contents;
use crate::game::spawn_with_id;
use crate::game::storage::unit_at;
use crate::game::world::Position;

/// `(x, y, item kind, count)` of each stack, in the unit on that tile.
/// A unit named twice holds each stack, in this order.
pub const STOCK: [(u16, u16, u16, u16); 26] = [
    (70, 100, 2, 3), // Ration x3
    (75, 100, 2, 2), // Ration x2
    (80, 100, 3, 1), // Battery x1
    (85, 100, 3, 2), // Battery x2
    // Two sets of EVA gear: suit, helmet, oxygen tank and gas mask.
    (84, 100, 27, 1),
    (84, 100, 28, 1),
    (84, 100, 22, 1),
    (84, 100, 12, 1),
    (86, 100, 27, 1),
    (86, 100, 28, 1),
    (86, 100, 22, 1),
    (86, 100, 12, 1),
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
];

/// Put [`STOCK`] into the station's storage units (spawned first, by
/// [`crate::game::storage::spawn_units`]). A tile with no unit gets its
/// stack on the floor instead.
pub fn stock_storage(world: &mut World) {
    for (x, y, kind, count) in STOCK {
        let item = world.resource::<Defs>().new_item(kind, count);
        let at = Position::primary(x, y);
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
