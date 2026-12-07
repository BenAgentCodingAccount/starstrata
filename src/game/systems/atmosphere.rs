//! The atmosphere tick system.

use std::collections::VecDeque;

use bevy_ecs::world::World;

use crate::game::atmosphere::{atmosphere_step_covered, exchange_across};
use crate::game::grid::Grids;
use crate::game::schedule::TickSystem;
use crate::game::world::PlayerCommand;

/// Atmosphere system: runs the atmosphere simulation step.
///
/// Registered with `RunCondition::FixedInterval(ATMOS_TICK_INTERVAL)` so it
/// runs every N ticks. The interval slows flow per game tick because the
/// flow per step is fixed.
pub struct AtmosphereSystem;

impl TickSystem for AtmosphereSystem {
    fn run(
        &mut self,
        world: &mut World,
        grids: &mut Grids,
        _tick: u64,
        _input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
        let _ = world;
        // Each level of each grid on its own, lowest first; a docked port's
        // outside side doesn't leak.
        let docks = &grids.docks;
        let covered: Vec<Vec<_>> = grids
            .iter()
            .map(|g| {
                g.levels
                    .zs()
                    .map(|z| docks.covered_ports(g.id, z))
                    .collect()
            })
            .collect();
        for (grid, covered) in grids.iter_mut().zip(&covered) {
            for ((_, level), covered) in grid.levels.iter_mut().zip(covered) {
                atmosphere_step_covered(&mut level.atmos, &level.tile_map, covered);
            }
        }
        // Then air and heat cross each dock, between the two port tiles.
        let links = grids.docks.links().to_vec();
        for link in links {
            if let Some((p, c)) = grids.pair_mut(link.parent.grid, link.child.grid) {
                let (Some(p), Some(c)) = (p.level_mut(link.parent.z), c.level_mut(link.child.z))
                else {
                    continue;
                };
                exchange_across(
                    &mut p.atmos,
                    &p.tile_map,
                    link.parent.tile,
                    &mut c.atmos,
                    &c.tile_map,
                    link.child.tile,
                );
            }
        }
    }
}
