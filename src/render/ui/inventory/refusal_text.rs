//! Why an item move was refused, as the player reads it. The simulation
//! only says which [`Refusal`]; the words are the viewport's.

use crate::game::equipment::{EquipSlot, Refusal};

/// The message for `refusal`; `slot_name` names a slot (from `slots.ron`)
/// for [`Refusal::Needs`].
pub fn refusal_text(refusal: Refusal, slot_name: impl Fn(EquipSlot) -> String) -> String {
    match refusal {
        Refusal::NoEquipment => "You can't carry anything".to_string(),
        Refusal::NoSuchItem => "That is no longer there".to_string(),
        Refusal::ZeroCount => "Nothing to move".to_string(),
        Refusal::AlreadyThere => "It is already there".to_string(),
        Refusal::NoHand => "No arm there to hold it".to_string(),
        Refusal::SlotTaken => "Something is already there".to_string(),
        Refusal::DoesNotFit => "It doesn't fit there".to_string(),
        Refusal::Needs(slot) => format!("You need to wear something in {} first", slot_name(slot)),
        Refusal::NotAContainer => "That can't hold anything".to_string(),
        Refusal::TooBig => "It is too big to go in".to_string(),
        Refusal::NotAllowed => "That doesn't take this kind of item".to_string(),
        Refusal::Full => "There is no room left in it".to_string(),
        Refusal::IntoItself => "A container can't go inside itself".to_string(),
        Refusal::NoRoom => "Your hands and bags are full".to_string(),
        Refusal::TooHeavy => "That would be too heavy to carry".to_string(),
        Refusal::NoPlace => "There is nowhere to put it down".to_string(),
        Refusal::NotEnough => "You don't carry enough of it".to_string(),
    }
}
