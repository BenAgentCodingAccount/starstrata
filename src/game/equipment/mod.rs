//! Equipment: what a character holds and wears (`docs/design/inventory-equipment.md`).
//!
//! For now only the slot kinds ([`EquipSlot`]); every rule about a slot
//! (its name, how big an item it takes, what it needs worn first, how it
//! is drawn) lives in `assets/defs/slots.ron` and `layers.ron`, read into
//! [`crate::game::defs::Defs`].

mod slot;

pub use slot::EquipSlot;
