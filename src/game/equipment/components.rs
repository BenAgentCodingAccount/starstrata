//! The equipment components: [`Equipment`] on a character (its hands and
//! worn slots), [`Contents`] on a container item or a [`StorageUnit`], and
//! [`Hand`].
//!
//! Carried items are entities with an `Item` and a `PersistId` but no
//! `Position`. One source of truth says where each one is: exactly one
//! [`Equipment`] slot or one [`Contents`] list names it. There is no
//! back-reference; [`super::carried`] walks a holder's tree to find an
//! item. Invariants (kept by [`super::rules`], checked on load):
//!
//! - an item without a `Position` is named once, by one slot or one
//!   container, and is reachable from one character's `Equipment`, a
//!   container item on the ground or a storage unit (so no container is
//!   inside itself);
//! - a carried item has no `Position`, and an item with a `Position` is on
//!   the ground and named by nobody;
//! - a `Contents` is never empty: the last item out removes it.

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use serde::{Deserialize, Serialize};

use super::EquipSlot;
use crate::game::world::{Heading, TileKind};

/// One of the two hands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Hand {
    /// The left hand: active when a character is made, as in tg.
    #[default]
    Left,
    /// The right hand.
    Right,
}

impl Hand {
    /// The slot this hand is.
    pub const fn slot(self) -> EquipSlot {
        match self {
            Hand::Left => EquipSlot::LeftHand,
            Hand::Right => EquipSlot::RightHand,
        }
    }

    /// The other hand.
    pub const fn other(self) -> Hand {
        match self {
            Hand::Left => Hand::Right,
            Hand::Right => Hand::Left,
        }
    }
}

/// What a character holds and wears: one item (or none) per slot, hands
/// included, and which hand is active. Works the same on the player and on
/// crew. Each named entity is a carried item (no `Position`).
#[derive(Component, Debug, Clone, Default, PartialEq, Eq)]
pub struct Equipment {
    /// By [`EquipSlot::index`].
    slots: [Option<Entity>; EquipSlot::ALL.len()],
    /// The hand pick-ups and tool use go to first.
    pub active: Hand,
}

impl Equipment {
    /// The item in `slot`, if any.
    pub fn get(&self, slot: EquipSlot) -> Option<Entity> {
        self.slots[slot.index()]
    }

    /// Put `item` in `slot` (or empty it). Only the rules call this, which
    /// keep the invariants in the module docs.
    pub(crate) fn set(&mut self, slot: EquipSlot, item: Option<Entity>) {
        self.slots[slot.index()] = item;
    }

    /// The slots in carried order: the active hand, the other hand, then
    /// the worn slots in [`EquipSlot`] order.
    pub fn order(&self) -> impl Iterator<Item = EquipSlot> {
        let hands = [self.active.slot(), self.active.other().slot()];
        let worn = EquipSlot::ALL.into_iter().filter(|s| !s.is_hand());
        hands.into_iter().chain(worn)
    }

    /// Every filled slot with its item, in carried order.
    pub fn filled(&self) -> impl Iterator<Item = (EquipSlot, Entity)> + '_ {
        self.order().filter_map(|s| self.get(s).map(|e| (s, e)))
    }
}

/// The items inside a container item or a storage unit, in stored order
/// (the order they went in). Never empty: a container with nothing inside
/// has none.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Contents(pub Vec<Entity>);

/// A storage unit's insides: an entity on a storage tile (its `Position`,
/// one per tile) that is not an item and that nobody carries. Its
/// [`Contents`] are what the unit holds, hidden from the floor; its size is
/// the tile kind's `storage` in `tiles.ron`. Made and removed with the tile
/// ([`crate::game::storage`]).
///
/// It keeps the kind of the tile it is on and its front, so nothing that moves items has
/// to read the map, which most tick systems hold outside the world
/// (`with_grids`). Neither is saved: loading reads them off the tile.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct StorageUnit {
    /// The kind of the tile.
    pub kind: TileKind,
    /// The side it is used from, if only from one ([`crate::game::front`]).
    pub front: Option<Heading>,
}
