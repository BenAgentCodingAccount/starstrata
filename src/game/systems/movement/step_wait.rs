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
use bevy_ecs::query::Without;
use bevy_ecs::world::World;

use crate::game::defs::Defs;
use crate::game::equipment::load::extra_step_ticks;
use crate::game::grid::Grids;
use crate::game::world::{MoveSpeed, Path, Position, StepCooldown};

/// Pass one tick of everyone's wait (the cooldown is removed once it reaches
/// 0) and say who waited. The waits of those who walk paths (crew, and
/// anyone given orders) are `crew_move_system`'s, which runs later in the
/// tick ([`crew_waits`]).
pub(super) fn pass_waits(world: &mut World) -> Vec<Entity> {
    let mut query = world.query_filtered::<(Entity, &mut StepCooldown), Without<Path>>();
    let mut waited = Vec::new();
    let mut over = Vec::new();
    for (who, mut left) in query.iter_mut(world) {
        if left.0 > 0 {
            waited.push(who);
        }
        if left.0 <= 1 {
            over.push(who);
        } else {
            left.0 -= 1;
        }
    }
    for who in over {
        world.entity_mut(who).remove::<StepCooldown>();
    }
    waited
}

/// Whether `who` walks paths and is still waiting out a step.
pub(super) fn crew_waits(world: &World, who: Entity) -> bool {
    world.get::<Path>(who).is_some() && world.get::<StepCooldown>(who).is_some_and(|c| c.0 > 0)
}

/// After `player` stepped: start the wait for what they carry (none when
/// unencumbered) and for what they stepped onto ([`cross_ticks`]).
pub(super) fn after_step(world: &mut World, grids: &Grids, player: Entity) {
    let Some(at) = world.get::<Position>(player).copied() else {
        return;
    };
    let extra = extra_step_ticks(world, player)
        .saturating_add(crate::game::guns::stance::wield_step_ticks(world, player))
        .saturating_add(crate::game::medical::injury_step_ticks(world, player))
        .saturating_add(crate::game::medical::lying::crawl_ticks(world, player))
        .saturating_add(cross_ticks(world, grids, at));
    // Those who walk paths go at their own pace, a tile a tick without a
    // `MoveSpeed`. `crew_move_system` takes the first tick of it off later
    // this tick.
    let walker = u16::from(world.get::<Path>(player).is_some());
    let pace = world.get::<MoveSpeed>(player).map(|m| m.ticks_per_step);
    let extra = extra.saturating_add(pace.unwrap_or(walker));
    let step = crate::game::medical::paced(world, player, extra.saturating_add(1));
    let extra = step.saturating_sub(1);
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
