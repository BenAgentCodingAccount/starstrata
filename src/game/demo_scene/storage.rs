//! The demo station's stocked storage units: rations, batteries and two
//! sets of EVA gear start inside the storage room's units (y = 100), not
//! on its floor.

use bevy_ecs::world::World;

use crate::game::defs::Defs;
use crate::game::equipment::Contents;
use crate::game::spawn_with_id;
use crate::game::storage::unit_at;
use crate::game::world::Position;

/// `(x, y, item kind, count)` of each stack, in the unit on that tile.
/// A unit named twice holds each stack, in this order.
pub const STOCK: [(u16, u16, u16, u16); 12] = [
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
