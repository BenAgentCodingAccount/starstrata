//! Where an item can go ([`ItemPlace`], in commands) and where a carried
//! item is ([`Location`]).

use bevy_ecs::entity::Entity;
use serde::{Deserialize, Serialize};

use super::{EquipSlot, Hand};

/// Where `PlayerCommand::MoveItem` puts an item: a hand, a worn slot, or
/// inside a carried container (by its `PersistId`). One place covers
/// equip, unequip and store.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemPlace {
    /// Into a hand (the same as `Slot` of that hand).
    Hand(Hand),
    /// Into a slot.
    Slot(EquipSlot),
    /// Into the carried container with this `PersistId`.
    Container(u64),
}

/// Where a carried item is: in a slot of its holder, or inside a container.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Location {
    /// In this slot (hands included) of the holder's `Equipment`.
    Worn(EquipSlot),
    /// Inside this container item.
    In(Entity),
}

/// A resolved [`ItemPlace`]: a slot, or a container entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Target {
    Slot(EquipSlot),
    Container(Entity),
}
