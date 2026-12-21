//! Items catching fire, burning and blowing up.
//!
//! - [`burn::fire_system`]: each tick after the atmosphere: loose items
//!   catch fire in hot air with oxygen to spare, burn (warming their tile,
//!   turning its oxygen into carbon dioxide) and are gone when burnt
//!   through, spilling what they held.
//! - [`blast::explode_at`]: what burns through and `explodes` blows up:
//!   tiles in reach are hit ([`crate::game::structure_damage::hit_tile`],
//!   which plans the mending on the player's grid), people in sight are
//!   hurt, and the middle tile's air gets a burst of heat.
//!
//! Only items lying loose (with a `Position`) burn: carried ones, and
//! those inside a container or a storage unit, are kept out of it. What
//! of an item kind burns is in `items.ron` (`burns`, `explodes`); the
//! rules in `fire.ron`. Heat leaves through the hull
//! (`crate::game::atmosphere`'s cooling).

pub mod blast;
pub mod burn;

pub use blast::explode_at;
pub use burn::{fire_system, set_alight};

use bevy_ecs::component::Component;
use serde::{Deserialize, Serialize};

/// An item that has burnt some: the ticks of burning it has left before
/// it is gone. Only on items that have caught fire, so the rest cost
/// nothing; it stays after a fire goes out.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemCondition {
    pub burn_left: u16,
}

/// An item on fire now. Always with an [`ItemCondition`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Burning;

#[cfg(test)]
mod tests;
