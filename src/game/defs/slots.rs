//! Slot definitions (`slots.ron`): every rule about an [`EquipSlot`]:
//! its name, the biggest item it takes, which items it takes, and which
//! slot must be worn for it to be used. Rules from /tg/station.

use serde::{Deserialize, Serialize};

use super::{Defs, ItemDef};
use crate::game::equipment::EquipSlot;

/// Which items a slot takes, besides the size limit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SlotFit {
    /// Items whose `slots` list it (a hat on the head).
    #[default]
    Listed,
    /// Any item up to the slot's size (hands, pockets).
    Any,
    /// Items with a tag the worn outer suit's `suit_storage_allows` lists.
    SuitStorage,
}

fn yes() -> bool {
    true
}

/// One slot's rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotDef {
    /// Which slot.
    pub slot: EquipSlot,
    /// Shown on the paperdoll and in menus.
    pub name: String,
    /// Volume of the largest item it takes, in millilitres.
    pub max_volume_ml: u32,
    /// Which items it takes. Default: [`SlotFit::Listed`].
    #[serde(default)]
    pub fit: SlotFit,
    /// Tags an item needs one of to go in; empty takes any. Default: none.
    #[serde(default)]
    pub allows: Vec<String>,
    /// The slot that must be worn for this one to hold anything (a belt
    /// needs a jumpsuit). Default: none.
    #[serde(default)]
    pub requires: Option<EquipSlot>,
    /// Whether what is in it is drawn on the body (pockets are not), and
    /// so has a place in `layers.ron`. Default true.
    #[serde(default = "yes")]
    pub drawn: bool,
    /// Ticks it takes to take what is in it off someone fallen
    /// ([`crate::game::looting`]). Default 0: at once.
    #[serde(default)]
    pub strip_ticks: u16,
}

impl Defs {
    /// The rules of `slot`.
    pub fn slot(&self, slot: EquipSlot) -> &SlotDef {
        self.slots
            .iter()
            .find(|d| d.slot == slot)
            .expect("validated definitions cover every slot")
    }

    /// Whether `item` may go in `slot` by the item and the slot alone: its
    /// size, its tags and the slot's `fit`. What else is worn (`requires`,
    /// the outer suit for [`SlotFit::SuitStorage`]) is checked by the caller;
    /// `suit` is the worn outer suit, if any.
    pub fn fits_slot(&self, item: &ItemDef, slot: EquipSlot, suit: Option<&ItemDef>) -> bool {
        let def = self.slot(slot);
        let by_fit = match def.fit {
            SlotFit::Listed => item.slots.contains(&slot),
            SlotFit::Any => true,
            SlotFit::SuitStorage => suit.is_some_and(|s| {
                !s.suit_storage_allows.is_empty() && item.has_any_tag(&s.suit_storage_allows)
            }),
        };
        by_fit && item.volume_ml <= def.max_volume_ml && item.has_any_tag(&def.allows)
    }

    /// Check `slots.ron` and items' slots: every slot has exactly one
    /// entry, a slot never requires itself, and every item fits each slot
    /// it lists.
    pub(super) fn validate_slots(&self) -> Result<(), String> {
        for slot in EquipSlot::ALL {
            let n = self.slots.iter().filter(|d| d.slot == slot).count();
            if n != 1 {
                return Err(format!(
                    "slots.ron: {slot:?} has {n} entries, needs exactly 1"
                ));
            }
        }
        if let Some(def) = self.slots.iter().find(|d| d.requires == Some(d.slot)) {
            return Err(format!("slots.ron: {:?} requires itself", def.slot));
        }
        for item in &self.items {
            for &slot in &item.slots {
                if self.slot(slot).fit != SlotFit::Listed || !self.fits_slot(item, slot, None) {
                    return Err(format!(
                        "items.ron: {} lists slot {slot:?}, which does not take it (size, tags or fit in slots.ron)",
                        item.name
                    ));
                }
            }
        }
        Ok(())
    }
}
