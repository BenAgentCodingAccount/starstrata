//! Equipment: what a character holds and wears, and what is inside it
//! (`docs/design/inventory-equipment.md`).
//!
//! - [`EquipSlot`]: the slot kinds; every rule about a slot (its name, how
//!   big an item it takes, what it needs worn first, how it is drawn) lives
//!   in `assets/defs/slots.ron` and `layers.ron`, read into
//!   [`crate::game::defs::Defs`].
//! - [`Equipment`], [`Contents`], [`Hand`]: the components, with the
//!   invariants that keep one source of truth for where an item is
//!   (`components.rs`).
//! - [`carried`]: reading a character's items in carried order, and their
//!   mass.
//! - [`load`]: encumbrance: the extra ticks per step for carried mass,
//!   and how much more fits under the hard limit.
//! - [`rules`]: equip, store, take out, pick up, drop and swap hands, for
//!   any character, returning a [`Refusal`] when they can't.
//! - [`outside`]: containers nobody carries (a box on the floor, a
//!   storage unit) that a character can reach into.
//! - [`stock`]: building costs and refunds by item kind.
//! - [`outfit`]: dressing a new character from `outfits.ron`.

pub mod carried;
mod components;
mod fit;
pub(crate) use fit::room_ahead;
pub mod kit;
pub mod load;
mod moves;
pub mod outfit;
pub mod outside;
mod place;
mod refusal;
pub mod rules;
mod slot;
pub mod stock;

pub use carried::{carried, carried_mass_g, Carried};
pub use components::{Contents, Equipment, Hand, StorageUnit};
pub(crate) use moves::despawn_tree;
pub use place::{ItemPlace, Location};
pub use refusal::Refusal;
pub use slot::EquipSlot;

#[cfg(test)]
mod tests;
