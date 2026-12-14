//! [`Gear`]: the item kind in each hand and worn slot of a character, as
//! [`super::Thing`] carries it so viewports can draw worn and held items
//! (sprite layers, docs/design/inventory-equipment.md). Plain `Copy` data
//! with no allocation; which picture each kind has is the viewport's
//! business.

use bevy_ecs::world::World;

use crate::game::equipment::{EquipSlot, Equipment};
use crate::game::world::Item;

/// The item kind (`Item::item_type_id`) in every slot of one character,
/// by [`EquipSlot::index`]; all empty for things that carry nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Gear([Option<u16>; EquipSlot::ALL.len()]);

impl Gear {
    /// Nothing held or worn.
    pub const NONE: Gear = Gear([None; EquipSlot::ALL.len()]);

    /// The kinds in `equipment`'s slots (a slot whose entity has no `Item`
    /// reads as empty).
    pub(crate) fn of(world: &World, equipment: &Equipment) -> Gear {
        let mut gear = Gear::NONE;
        for slot in EquipSlot::ALL {
            gear.0[slot.index()] = equipment
                .get(slot)
                .and_then(|e| world.get::<Item>(e))
                .map(|item| item.item_type_id);
        }
        gear
    }

    /// The item kind in `slot`, if any.
    pub fn get(&self, slot: EquipSlot) -> Option<u16> {
        self.0[slot.index()]
    }

    /// This gear with `kind` in `slot` (for building gear by hand).
    pub fn with(mut self, slot: EquipSlot, kind: Option<u16>) -> Gear {
        self.0[slot.index()] = kind;
        self
    }
}
