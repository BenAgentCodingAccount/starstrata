//! Guns (`docs/design/projectiles.md`).
//!
//! - [`ammo`]: what is loaded in a gun, a magazine or a power cell, and
//!   loading and unloading them.
//! - [`stance`]: how a gun is held, in one hand or two, and how far off
//!   the aim it shoots.
//! - [`fire`]: pulling the trigger; [`flight`]: shots in flight and what
//!   they hit, by the geometry in [`path`] and the shape of people in
//!   [`figure`].
//! - [`trace`]: what shots did last tick, for viewports.
//! - [`recharge`]: power cells charging in a recharger.
//! - [`gun_system`]: the player's gun commands, right after the item
//!   system, and each tick of holding a gun.

pub mod ammo;
pub mod figure;
pub mod fire;
pub mod flight;
pub mod path;
pub mod recharge;
pub mod stance;
pub mod trace;

use bevy_ecs::world::World;

use crate::game::engine::DesignatedPlayer;
use crate::game::equipment::carried::find_by_id;
use crate::game::schedule::{with_grids, TickCommands};
use crate::game::world::PlayerCommand;

pub use ammo::{GunLoad, LoadRefusal, Rounds};
pub use flight::{projectile_system, Projectile};
pub use recharge::recharge_system;
pub use stance::Stance;
pub use trace::{ShotEnd, ShotTrace};

/// Gun system: processes the player's `Fire`, `Wield`, `LoadAmmo`, `Unload`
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
                PlayerCommand::Fire { .. }
                | PlayerCommand::Wield
                | PlayerCommand::LoadAmmo { .. }
                | PlayerCommand::Unload { .. }
                | PlayerCommand::Reload,
            ) => commands.0.pop_front(),
            _ => None,
        }
    };
    let carried = |world: &World, id: u64| find_by_id(world, player, id).map(|c| c.item);
    match command {
        Some(PlayerCommand::Fire { x, y }) => with_grids(world, |world, grids| {
            let _ = fire::fire(world, grids, player, (x, y));
        }),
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
mod fire_tests;
#[cfg(test)]
mod stance_tests;
#[cfg(test)]
mod tests;
