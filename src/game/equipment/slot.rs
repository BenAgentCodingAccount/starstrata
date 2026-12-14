//! [`EquipSlot`]: the places on a body an item can be held or worn. The
//! names and the set come from /tg/station (its `ITEM_SLOT_*`).

use serde::{Deserialize, Serialize};

/// One place on a body an item can go: the two hands and the 17 worn
/// slots. The declaration order is stable: it is the order the defs list
/// slots in, the order carried items are searched (hands, then worn slots)
/// and the order saves name them by. Add new slots at the end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum EquipSlot {
    /// The left hand.
    LeftHand,
    /// The right hand.
    RightHand,
    /// On the back (a backpack, a tank).
    Back,
    /// Around the waist (a toolbelt). Needs a jumpsuit.
    Belt,
    /// The ID card. Needs a jumpsuit.
    Id,
    /// Under-clothes (tg's ICLOTHING).
    Jumpsuit,
    /// Over-clothes: vests, coats, suits (tg's OCLOTHING).
    OuterSuit,
    /// Clipped to the outer suit. Needs one.
    SuitStorage,
    /// The hands' covering.
    Gloves,
    /// Glasses and goggles (tg's EYES).
    Glasses,
    /// Headsets.
    Ears,
    /// Masks.
    Mask,
    /// Hats and helmets.
    Head,
    /// Shoes and boots (tg's FEET).
    Shoes,
    /// Ties, scarves, cloaks.
    Neck,
    /// The jumpsuit's left pocket. Needs a jumpsuit.
    LeftPocket,
    /// The jumpsuit's right pocket. Needs a jumpsuit.
    RightPocket,
    /// Cuffs on the wrists.
    Handcuffs,
    /// Cuffs on the ankles.
    Legcuffs,
}

impl EquipSlot {
    /// Every slot, in declaration order.
    pub const ALL: [EquipSlot; 19] = [
        EquipSlot::LeftHand,
        EquipSlot::RightHand,
        EquipSlot::Back,
        EquipSlot::Belt,
        EquipSlot::Id,
        EquipSlot::Jumpsuit,
        EquipSlot::OuterSuit,
        EquipSlot::SuitStorage,
        EquipSlot::Gloves,
        EquipSlot::Glasses,
        EquipSlot::Ears,
        EquipSlot::Mask,
        EquipSlot::Head,
        EquipSlot::Shoes,
        EquipSlot::Neck,
        EquipSlot::LeftPocket,
        EquipSlot::RightPocket,
        EquipSlot::Handcuffs,
        EquipSlot::Legcuffs,
    ];

    /// Its place in [`EquipSlot::ALL`] (declaration order).
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Whether it is a hand (not worn).
    pub const fn is_hand(self) -> bool {
        matches!(self, EquipSlot::LeftHand | EquipSlot::RightHand)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_lists_every_slot_once_in_order() {
        let mut sorted = EquipSlot::ALL;
        sorted.sort();
        assert_eq!(sorted, EquipSlot::ALL, "ALL is in declaration order");
        assert!(EquipSlot::ALL.windows(2).all(|w| w[0] < w[1]), "no repeats");
        assert!(EquipSlot::LeftHand.is_hand() && !EquipSlot::Back.is_hand());
    }
}
