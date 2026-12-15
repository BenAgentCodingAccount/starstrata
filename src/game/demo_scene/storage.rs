//! The demo station's stocked storage units: rations and batteries start
//! inside the storage room's units (y = 100), not on its floor.

use bevy_ecs::world::World;

use crate::game::defs::Defs;
use crate::game::equipment::Contents;
use crate::game::spawn_with_id;
use crate::game::storage::unit_at;
use crate::game::world::Position;

/// `(x, y, item kind, count)` of each stack, in the unit on that tile.
pub const STOCK: [(u16, u16, u16, u16); 4] = [
    (70, 100, 2, 3), // Ration x3
    (75, 100, 2, 2), // Ration x2
    (80, 100, 3, 1), // Battery x1
    (85, 100, 3, 2), // Battery x2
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
                world.entity_mut(unit).insert(Contents(vec![stack]));
            }
            None => {
                spawn_with_id(world, (at, item));
            }
        }
    }
}
