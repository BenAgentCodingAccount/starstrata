//! What people nobody possesses do when there are enemies about
//! (`combat`): fight, hide, or close in.
//!
//! - [`combat::combat_system`]: each tick, before `crew_plan_system`.
//! - [`foes`]: who is on whose side, alive, and in sight of whom.
//! - [`shoot`]: aiming, worse than the player's own hand
//!   (`handling.ron` `ai`), through the same `Fire` command.
//! - [`angle`]: whom to shoot without hitting a friend, and stepping
//!   aside for a clear shot; [`line_of_fire`]: whom a shot puts at risk.
//! - [`encounter`]: the player's people fighting, backing off or panicking,
//!   and staying out of an enemy's view after.
//! - [`hide`]: the unarmed get out of their enemies' sight.
//! - [`advance`]: a faction's people close in on their enemies, or on the
//!   power that keeps them alive.
//! - [`raiders`]: making a faction's armed people (scenes, tests, the
//!   debug key).

pub mod advance;
pub mod angle;
pub mod combat;
pub mod encounter;
pub mod foes;
pub mod hide;
pub mod line_of_fire;
pub mod raiders;
pub mod shoot;

pub use combat::{combat_system, Engaged};
pub use line_of_fire::offset;

#[cfg(test)]
mod tests;
