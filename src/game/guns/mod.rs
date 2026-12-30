//! Guns (`docs/design/projectiles.md`).
//!
//! - [`ammo`]: what is loaded in a gun, a magazine or a power cell, and
//!   loading and unloading them.
//! - [`stance`]: how a gun is held, in one hand or two, and how far off
//!   the aim it shoots.
//! - [`fire`]: pulling the trigger; [`flight`]: shots in flight and what
//!   they hit, by the geometry in [`path`] and the shape of people in
//!   [`figure`].
//! - [`weapon`]: what a shot comes from, a gun or a turret.
//! - [`trace`]: what shots did last tick, for viewports.
//! - [`recharge`]: power cells charging in a recharger.
//! - [`gun_system`]: gun commands, right after the item
//!   system, and each tick of holding a gun.

pub mod ammo;
pub mod figure;
pub mod fire;
pub mod flight;
pub mod path;
pub mod recharge;
pub mod stance;
pub mod surface;
pub mod trace;
pub mod weapon;

use bevy_ecs::entity::Entity;
use bevy_ecs::query::With;
use bevy_ecs::world::World;

use crate::game::equipment::carried::find_by_id;
use crate::game::equipment::Equipment;
use crate::game::orders::take_commands;
use crate::game::schedule::with_grids;
use crate::game::world::PlayerCommand;

pub use ammo::{GunLoad, LoadRefusal, Rounds};
pub use flight::{projectile_system, Projectile};
pub use recharge::recharge_system;
pub use stance::Stance;
pub use trace::{ShotEnd, ShotTrace};
pub use weapon::Weapon;

/// Gun system: processes each actor's `Fire`, `Wield`, `LoadAmmo`, `Unload`
/// and `Reload` commands, after everyone's tick of holding the gun in their active
/// hand ([`stance::keep`]). A refused command changes nothing.
pub fn gun_system(world: &mut World) {
    let mut armed = world.query_filtered::<Entity, With<Equipment>>();
    let armed: Vec<Entity> = armed.iter(world).collect();
    for who in armed {
        stance::keep(world, who);
    }
    let orders = take_commands(world, |c| {
        matches!(
            c,
            PlayerCommand::Fire { .. }
                | PlayerCommand::Wield
                | PlayerCommand::LoadAmmo { .. }
                | PlayerCommand::Unload { .. }
                | PlayerCommand::Reload
        )
    });
    for order in orders {
        resolve(world, order.actor, order.command);
    }
}

/// Carry out one gun command for `player`; refusals are dropped.
fn resolve(world: &mut World, player: Entity, command: PlayerCommand) {
    let carried = |world: &World, id: u64| find_by_id(world, player, id).map(|c| c.item);
    match command {
        PlayerCommand::Fire { x, y } => with_grids(world, |world, grids| {
            let _ = fire::fire(world, grids, player, (x, y));
        }),
        PlayerCommand::Wield => {
            let _ = stance::toggle_wield(world, player);
        }
        PlayerCommand::LoadAmmo { ammo, into } => {
            if let (Some(ammo), Some(into)) = (carried(world, ammo), carried(world, into)) {
                let _ = ammo::load(world, player, ammo, into);
            }
        }
        PlayerCommand::Unload { item } => {
            if let Some(item) = carried(world, item) {
                let _ = ammo::unload(world, player, item);
            }
        }
        PlayerCommand::Reload => {
            let _ = ammo::reload(world, player);
        }
        _ => {}
    }
}

#[cfg(test)]
mod fire_tests;
#[cfg(test)]
mod made_tests;
#[cfg(test)]
mod stance_tests;
#[cfg(test)]
mod tests;
