//! [`Gear`]: the item kind in each hand and worn slot of a character, as
//! [`super::Thing`] carries it so viewports can draw worn and held items
//! (sprite layers, docs/design/inventory-equipment.md). Plain `Copy` data
//! with no allocation; which picture each kind has is the viewport's
//! business. It also says which hand's gun both hands are on.

use bevy_ecs::world::World;

use crate::game::equipment::{EquipSlot, Equipment};
use crate::game::world::Item;

/// The item kind (`Item::item_type_id`) in every slot of one character,
/// by [`EquipSlot::index`], and whether a gun is wielded; all empty for
/// things that carry nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Gear {
    kinds: [Option<u16>; EquipSlot::ALL.len()],
    wielded: Option<EquipSlot>,
    limbs: Option<Limbs>,
}

/// The item kind each arm and leg is, `None` for one that is gone: left and
/// right arm, left and right leg.
pub type Limbs = [Option<u16>; 4];

impl Gear {
    /// Nothing held or worn.
    pub const NONE: Gear = Gear {
        kinds: [None; EquipSlot::ALL.len()],
        wielded: None,
        limbs: None,
    };

    /// The kinds in `equipment`'s slots (a slot whose entity has no `Item`
    /// reads as empty). `wielded`: both hands are on the gun in the active
    /// one.
    pub(crate) fn of(world: &World, equipment: &Equipment, wielded: bool) -> Gear {
        let mut gear = Gear::NONE;
        gear.wielded = wielded.then(|| equipment.active.slot());
        for slot in EquipSlot::ALL {
            gear.kinds[slot.index()] = equipment
                .get(slot)
                .and_then(|e| world.get::<Item>(e))
                .map(|item| item.item_type_id);
        }
        gear
    }

    /// The item kind in `slot`, if any.
    pub fn get(&self, slot: EquipSlot) -> Option<u16> {
        self.kinds[slot.index()]
    }

    /// This gear with `kind` in `slot` (for building gear by hand).
    pub fn with(mut self, slot: EquipSlot, kind: Option<u16>) -> Gear {
        self.kinds[slot.index()] = kind;
        self
    }

    /// This gear on someone with these limbs.
    pub fn with_limbs(mut self, limbs: Option<Limbs>) -> Gear {
        self.limbs = limbs;
        self
    }

    /// Their limbs, unless they are all their own.
    pub fn limbs(&self) -> Option<Limbs> {
        self.limbs
    }

    /// The hand whose gun both hands are on, if one is wielded.
    pub fn wielded(&self) -> Option<EquipSlot> {
        self.wielded
    }

    /// This gear with both hands on the gun in `slot` (for building gear by
    /// hand).
    pub fn with_wielded(mut self, slot: EquipSlot) -> Gear {
        self.wielded = Some(slot);
        self
    }
}
