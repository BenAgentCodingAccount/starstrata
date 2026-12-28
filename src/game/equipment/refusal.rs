//! [`Refusal`]: why an equipment rule said no, so a UI can explain it.

use super::EquipSlot;

/// Why an equip, store, take, pick-up or drop did not happen. Nothing
/// changed when a rule returns one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The character has no `Equipment`.
    NoEquipment,
    /// The item (or the target container) is not carried by them, or not
    /// on the ground for a pick-up.
    NoSuchItem,
    /// A count of 0.
    ZeroCount,
    /// The item is already there.
    AlreadyThere,
    /// The slot holds something else (or a full stack of the same).
    SlotTaken,
    /// They have lost the arm.
    NoHand,
    /// The slot does not take that item (its kind, size or tags).
    DoesNotFit,
    /// The slot needs this other slot worn first.
    Needs(EquipSlot),
    /// The target holds nothing: it is not a container.
    NotAContainer,
    /// The item is bigger than the container's largest item.
    TooBig,
    /// The container does not take items with that item's tags.
    NotAllowed,
    /// The container has no room left for even one.
    Full,
    /// A container can't go inside itself or anything inside it.
    IntoItself,
    /// A pick-up found no hand or worn storage with room.
    NoRoom,
    /// Taking even one more would carry more than the hard limit
    /// (`encumbrance.ron`).
    TooHeavy,
    /// The character stands nowhere, so has no feet to drop at.
    NoPlace,
    /// Not enough of an item kind is carried.
    NotEnough,
}
