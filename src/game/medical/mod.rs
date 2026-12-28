//! The medical system (`docs/design/medical.md`): bodies of parts and
//! organs, damage and its sources, the stages from hurt to dead, and
//! slow healing. Every number is in `assets/defs/medical.ron`
//! ([`crate::game::defs::MedicalDef`]).
//!
//! - [`kinds`]: body parts, organs, damage kinds.
//! - [`armor`]: attacks on a body, and the armour that takes its share.
//! - [`body`]: the [`Body`] component and its damage rules.
//! - [`gear`]: what worn gear does (seals, cold and heat, breath masks,
//!   gas tanks).
//! - [`exposure`]: what a body's tile and gear do to it each tick.
//! - [`life`]: one tick of a living body.
//! - [`reagents`]: reagent kinds and mixes; [`chemistry`]: reagents at
//!   work in a body; [`medicine`]: pills, bottles, syringes and medipens.
//! - [`cuts`]: sharp items and bare hands and feet.
//! - [`wound_care`]: bandages and the like on a body part;
//!   [`treatment`]: treating as a timed action.
//! - [`hunger`]: going hungry, weak and starving, and eating.
//! - [`sockets`]: the organs and limbs a body has, grown or made, and what
//!   they come to; [`sever`]: losing a limb to a heavy hit.
//! - [`orders`]: what the player ordered done to someone.
//! - [`system`]: `medical_system` and `downed_input_system`.

pub mod armor;
pub mod body;
pub mod chemistry;
pub mod cuts;
pub mod exhale;
pub mod exposure;
pub mod gear;
pub mod hazard;
pub mod hunger;
pub mod iv;
pub mod kinds;
pub mod life;
pub mod lying;
pub mod medicine;
pub mod orders;
pub mod reagents;
pub mod sever;
pub mod sleeper;
pub mod sockets;
pub mod surgery;
pub mod system;
pub mod treatment;
pub mod wound_care;

pub use body::{Body, PartDamage, Stage};
pub use gear::{fill_tanks_system, GasTank, Worn};
pub use iv::{BloodLeft, IvLine};
pub use kinds::{BloodType, BodyPart, DamageKind, Organ, OrganKind};
pub use lying::{head_of, is_lying, is_prone, lying_on, rest, Lying};
pub use medicine::{MedicineContents, MedicineRefusal};
pub use orders::{MedicalOrder, MedicalOrders};
pub use reagents::{Reagent, Reagents};
pub use sockets::{Abilities, OrganPart, OrganStats, Sockets};
pub use surgery::{Operation, OperationKind, OrganDamage, SurgeryStep};
pub use system::{
    downed_input_system, give_bodies, injury_step_ticks, is_downed, medical_system, paced,
};
pub use treatment::Treating;

#[cfg(test)]
mod tests;
