//! Recharging power cells (`docs/design/projectiles.md`, decision 14): a
//! tile kind with `recharge_ticks` in `tiles.ron` (the recharger) is a
//! storage unit that, while it has power, puts a shot back into every
//! power cell in it, loose or in a gun, each time that many ticks pass.
//!
//! The beat comes from the saved tick count, so a recharger keeps no state
//! of its own: one just filled waits at most one beat for its first shot.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::ammo;
use crate::game::defs::Defs;
use crate::game::equipment::carried::contents;
use crate::game::equipment::StorageUnit;
use crate::game::grid::Grids;
use crate::game::read;
use crate::game::schedule::TickCount;
use crate::game::storage;
use crate::game::world::Position;

/// Recharge system: what lies in a powered recharger gains a shot on its
/// beat. Runs after the guns, on this tick's power.
pub fn recharge_system(world: &mut World) {
    let beats = |ticks: u32| {
        ticks > 0 && (world.resource::<TickCount>().0 + 1).is_multiple_of(u64::from(ticks))
    };
    // No kind beats on most ticks: then there is nothing to look for.
    if !(world.resource::<Defs>().tiles.iter()).any(|t| beats(t.recharge_ticks)) {
        return;
    }
    // Each item is charged on its own, so the order can't matter.
    let charging: Vec<Entity> = read::with::<StorageUnit>(world)
        .filter_map(|(e, _)| Some((e.id(), *e.get::<Position>()?)))
        .filter(|&(unit, at)| {
            storage::unit_def(world, unit).is_some_and(|t| beats(t.recharge_ticks))
                && powered(world.resource::<Grids>(), at)
        })
        .flat_map(|(unit, _)| contents(world, unit).iter().copied())
        .collect();
    for item in charging {
        ammo::recharge(world, item);
    }
}

/// Whether the machine on tile `at` has power this tick.
fn powered(grids: &Grids, at: Position) -> bool {
    grids
        .get(at.grid)
        .and_then(|g| g.level(at.z))
        .is_some_and(|l| l.power.powered.binary_search(&(at.x, at.y)).is_ok())
}

#[cfg(test)]
#[path = "recharge_tests.rs"]
mod tests;
