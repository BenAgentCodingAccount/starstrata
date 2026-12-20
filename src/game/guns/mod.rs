//! Guns (`docs/design/projectiles.md`).
//!
//! - [`ammo`]: what is loaded in a gun, a magazine or a power cell, and
//!   loading and unloading them.
//! - [`stance`]: how a gun is held, in one hand or two, and how far off
//!   the aim it shoots.
//! - [`gun_system`]: the player's gun commands, right after the item
//!   system, and each tick of holding a gun.

pub mod ammo;
pub mod stance;

use bevy_ecs::world::World;

use crate::game::engine::DesignatedPlayer;
use crate::game::equipment::carried::find_by_id;
use crate::game::schedule::TickCommands;
use crate::game::world::PlayerCommand;

pub use ammo::{GunLoad, LoadRefusal, Rounds};
pub use stance::Stance;

/// Gun system: processes the player's `Wield`, `LoadAmmo`, `Unload`
/// and `Reload` commands, after a tick of holding the gun in their active
/// hand ([`stance::keep`]). A refused command changes nothing.
pub fn gun_system(world: &mut World) {
    let Some(player) = world.get_resource::<DesignatedPlayer>().and_then(|d| d.0) else {
        return;
    };
    stance::keep(world, player);
    let command = {
        let mut commands = world.resource_mut::<TickCommands>();
        match commands.0.front() {
            Some(
                PlayerCommand::Wield
                | PlayerCommand::LoadAmmo { .. }
                | PlayerCommand::Unload { .. }
                | PlayerCommand::Reload,
            ) => commands.0.pop_front(),
            _ => None,
        }
    };
    let carried = |world: &World, id: u64| find_by_id(world, player, id).map(|c| c.item);
    match command {
        Some(PlayerCommand::Wield) => {
            let _ = stance::toggle_wield(world, player);
        }
        Some(PlayerCommand::LoadAmmo { ammo, into }) => {
            if let (Some(ammo), Some(into)) = (carried(world, ammo), carried(world, into)) {
                let _ = ammo::load(world, player, ammo, into);
            }
        }
        Some(PlayerCommand::Unload { item }) => {
            if let Some(item) = carried(world, item) {
                let _ = ammo::unload(world, player, item);
            }
        }
        Some(PlayerCommand::Reload) => {
            let _ = ammo::reload(world, player);
        }
        _ => {}
    }
}

#[cfg(test)]
mod stance_tests;
#[cfg(test)]
mod tests;
