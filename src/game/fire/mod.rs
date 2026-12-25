//! Things catching fire, burning and blowing up.
//!
//! - [`burn::fire_system`]: each tick after the atmosphere: loose items
//!   catch fire in hot air with oxygen to spare, burn (warming their tile,
//!   turning its oxygen into carbon dioxide) and are gone when burnt
//!   through, spilling what they held.
//! - Fires on tiles ([`tiles`]): furniture that burns, crops, and what sparks
//!   lit. What burnt through is gone, and built again as broken things are.
//! - Spreading ([`spread`]): now and then to what burns near a fire and in
//!   sight of it. Shots that burn, machines breaking and reactors going wrong
//!   start fires.
//! - Putting it out ([`extinguish`]): sprays from fire extinguishers.
//! - [`blast::explode_at`]: what burns through and `explodes` blows up:
//!   tiles in reach are hit ([`crate::game::structure_damage::hit_tile`],
//!   which plans the mending on the player's grid), people in sight are
//!   hurt, and the middle tile's air gets a burst of heat.
//!
//! Walls and floors never burn. Only items lying loose (with a `Position`) burn: carried ones, and
//! those inside a container or a storage unit, are kept out of it. What
//! of an item kind burns is in `items.ron` (`burns`, `explodes`), of a tile
//! kind in `tiles.ron` (`burns`); the
//! rules in `fire.ron`. Heat leaves through the hull
//! (`crate::game::atmosphere`'s cooling).

pub mod blast;
pub mod burn;
pub mod extinguish;
pub mod spread;
pub mod tiles;

pub use blast::explode_at;
pub use burn::{fire_system, set_alight};
pub use tiles::TileFire;

use bevy_ecs::component::Component;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::defs::Defs;
use crate::game::read::with;
use crate::game::world::{Item, Position};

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

/// Whether a loose item that burns, and isn't alight, lies at `at`.
fn has_what_burns(world: &World, at: Position) -> bool {
    let defs = world.resource::<Defs>();
    let mut here = with::<Item>(world).filter(|(e, _)| e.get::<Position>() == Some(&at));
    here.any(|(e, item)| !e.contains::<Burning>() && defs.burns(item.item_type_id).is_some())
}

#[cfg(test)]
mod tests;
