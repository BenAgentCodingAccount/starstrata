//! The wait between an encumbered or hurt player's steps
//! (`docs/design/inventory-equipment.md`, "Encumbrance (PR 3)"; injuries:
//! `docs/design/medical.md`, decision 6, and a wielded gun:
//! `docs/design/projectiles.md`, decision 3, the same way).
//!
//! A move or climb that changes where the player stands while they carry
//! more than the soft limit sets their [`StepCooldown`] to the extra ticks
//! per step (`encumbrance.ron`), as a crew member's step does. Each later
//! tick takes one off; while it is above 0 `movement_system` resolves no
//! move, and the queued move or climb stays at the front of the queue, so
//! held or queued input is never lost. So a step with `n` extra ticks is
//! followed by `n` ticks of waiting before the next.
//!
//! Turns (`Face`) are not steps: they still apply at once (`face_system`
//! runs before `movement_system`). Blocked moves, a door opened by walking
//! into it and other commands cost no wait.
//!
//! The player has a `StepCooldown` only while waiting (it is removed on
//! reaching 0), so an unencumbered game's state is unchanged. It is saved
//! like the crew's, so a game saved mid-wait goes on the same after a load.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::defs::Defs;
use crate::game::equipment::load::extra_step_ticks;
use crate::game::grid::Grids;
use crate::game::world::{Position, StepCooldown};

/// Whether `player` is waiting out a step this tick; if so, one tick of
/// the wait passes (the cooldown is removed once it reaches 0).
pub(super) fn waiting(world: &mut World, player: Entity) -> bool {
    let Some(left) = world.get::<StepCooldown>(player).map(|c| c.0) else {
        return false;
    };
    if left <= 1 {
        world.entity_mut(player).remove::<StepCooldown>();
    } else if let Some(mut c) = world.get_mut::<StepCooldown>(player) {
        c.0 = left - 1;
    }
    left > 0
}

/// After this tick's move: when `player` no longer stands at `before`,
/// start the wait for what they carry (none when unencumbered) and for
/// what they stepped onto ([`cross_ticks`]).
pub(super) fn after_move(world: &mut World, grids: &Grids, player: Entity, before: Position) {
    let Some(at) = world.get::<Position>(player).copied() else {
        return;
    };
    if at == before {
        return;
    }
    let extra = extra_step_ticks(world, player)
        .saturating_add(crate::game::guns::stance::wield_step_ticks(world, player))
        .saturating_add(crate::game::medical::injury_step_ticks(world, player))
        .saturating_add(crate::game::medical::lying::crawl_ticks(world, player))
        .saturating_add(cross_ticks(world, grids, at));
    if extra > 0 {
        world.entity_mut(player).insert(StepCooldown(extra));
    }
}

/// Extra ticks a step onto the tile at `at` takes (`cross_ticks` in
/// `tiles.ron`): climbing through a broken window is slow.
pub(crate) fn cross_ticks(world: &World, grids: &Grids, at: Position) -> u16 {
    grids
        .get(at.grid)
        .and_then(|g| g.level(at.z))
        .and_then(|l| l.tile_map.tile(at.x, at.y))
        .map_or(0, |kind| world.resource::<Defs>().tile(kind).cross_ticks)
}
