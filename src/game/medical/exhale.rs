//! Breathing's mark on the air (`docs/design/medical.md`, decision 8):
//! every living body of the player's turns the oxygen it breathes into
//! carbon dioxide on the tile it is on. On internals the tank gives the oxygen
//! ([`super::gear::take_breath`]) and only the carbon dioxide goes to the
//! tile. How often and how much: `breathing` in `medical.ron`.
//!
//! Only the player's people foul the air: nobody keeps the others' air
//! good, and they must last however long they wait to be found.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::Body;
use crate::game::allegiance::allegiance_of;
use crate::game::atmosphere::Gas;
use crate::game::defs::Defs;
use crate::game::grid::Grids;
use crate::game::schedule::TickCount;
use crate::game::world::Position;

/// Every living body of the player's among `everyone` (in `PersistId` order) breathes out,
/// on the ticks it is time to.
pub fn exhale_all(world: &World, grids: &mut Grids, everyone: &[Entity]) {
    let b = &world.resource::<Defs>().medical.breathing;
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    if b.exhale_every == 0 || !tick.is_multiple_of(u64::from(b.exhale_every)) {
        return;
    }
    for &who in everyone {
        if !allegiance_of(world, who).is_player() {
            continue;
        }
        let Some(body) = world.get::<Body>(who).filter(|b| !b.dead) else {
            continue;
        };
        let Some(&at) = world.get::<Position>(who) else {
            continue;
        };
        exhale(grids, at, body.internals, b.exhale_amount);
    }
}

/// A breath out at `at`: `amount` of the tile's oxygen becomes carbon
/// dioxide, or, from a tank, `amount` carbon dioxide joins the air there.
/// Nothing on a tile with no air: it is lost to space.
pub fn exhale(grids: &mut Grids, at: Position, from_tank: bool, amount: u32) {
    let Some(level) = grids.get_mut(at.grid).and_then(|g| g.level_mut(at.z)) else {
        return;
    };
    let atmos = &mut level.atmos;
    if atmos.mix(at.x, at.y).total() == 0 {
        return;
    }
    if from_tank {
        atmos.add_gas(at.x, at.y, Gas::CO2, amount);
    } else {
        atmos.convert_gas(at.x, at.y, Gas::O2, Gas::CO2, amount);
    }
}
