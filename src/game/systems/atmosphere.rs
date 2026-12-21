//! The atmosphere tick system.

use std::collections::BTreeMap;

use bevy_ecs::system::Local;
use bevy_ecs::world::World;

use crate::game::atmosphere::{
    atmosphere_step_covered, exchange_across, mix_across, mix_step, COOL_EVERY, MIX_INTERVAL,
};
use crate::game::defs::Defs;
use crate::game::grid::{GridId, Grids};
use crate::game::schedule::{with_grids, TickCount};
use crate::game::vertical::{openings, Through};

/// Atmosphere system: runs the atmosphere simulation step.
///
/// Scheduled with `every_nth_tick(ATMOS_TICK_INTERVAL)` so it
/// runs every N ticks. The interval slows flow per game tick because the
/// flow per step is fixed.
///
/// Each step, in a fixed order:
/// 1. every level of every grid steps on its own, lowest first;
/// 2. air and heat cross between levels, at every tile whose floor lets air
///    through ([`openings`]), lowest pair of levels first, tiles row-major;
/// 3. air and heat cross each dock, between the two port tiles.
///
/// Both crossings use [`exchange_across`]: the same rules as neighbours on
/// one level.
///
/// Every [`MIX_INTERVAL`] ticks, after those, the gases mix ([`mix_step`]):
/// each level on its own, then across the same openings and docks
/// ([`mix_across`]). Every [`COOL_EVERY`] ticks, last, every tile is pulled
/// toward room temperature (`Atmosphere::cool`).
/// Air openings between a level and the one above, with the upper level's
/// generation they were found from.
type Openings = (u64, Vec<(u16, u16)>);

#[derive(Default)]
pub struct AtmosphereState {
    /// Where air crosses between each level and the one above it, by
    /// `(grid, lower z)`, with the generation of the upper level it was
    /// found from. Derived from the tiles, so never saved.
    openings: BTreeMap<(GridId, i16), Openings>,
}

impl AtmosphereState {
    pub fn new() -> Self {
        Self::default()
    }

    /// The air openings above level `lower_z` of `grid`, found again only
    /// when the level above has changed.
    fn air_openings(
        &mut self,
        grid: &crate::game::grid::Grid,
        defs: &Defs,
        lower_z: i16,
    ) -> &[(u16, u16)] {
        let generation = grid
            .level(lower_z + 1)
            .map_or(0, |l| l.tile_map.generation());
        let entry = self
            .openings
            .entry((grid.id, lower_z))
            .or_insert_with(|| (generation, openings(grid, defs, lower_z, Through::Air)));
        if entry.0 != generation {
            *entry = (generation, openings(grid, defs, lower_z, Through::Air));
        }
        &entry.1
    }
}

impl AtmosphereState {
    /// One tick's update, keeping the caches for the next.
    pub(crate) fn run(&mut self, world: &mut World, grids: &mut Grids) {
        // 1. Each level of each grid on its own, lowest first; a docked
        // port's outside side doesn't leak.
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
        // 2. Between levels.
        let defs = world.resource::<Defs>();
        for grid in grids.iter_mut() {
            let (lowest, highest) = (grid.levels.lowest(), grid.levels.highest());
            for lower_z in lowest..highest {
                let tiles = self.air_openings(grid, defs, lower_z).to_vec();
                if tiles.is_empty() {
                    continue;
                }
                let (low, high) = grid
                    .levels
                    .pair_mut(lower_z)
                    .expect("both levels are in range");
                for tile in tiles {
                    exchange_across(
                        &mut low.atmos,
                        &low.tile_map,
                        tile,
                        &mut high.atmos,
                        &high.tile_map,
                        tile,
                    );
                }
            }
        }
        // 3. Then air and heat cross each dock, between the two port tiles.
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
        let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
        if tick.is_multiple_of(MIX_INTERVAL) {
            self.mix(world, grids);
        }
        // 4. Every `COOL_EVERY` ticks, the hull pulls each tile toward
        // room temperature.
        if tick.is_multiple_of(COOL_EVERY) {
            for grid in grids.iter_mut() {
                for (_, level) in grid.levels.iter_mut() {
                    level.atmos.cool();
                }
            }
        }
    }

    /// The gases mixing: each level on its own, lowest first, then across
    /// the openings between levels and the docks, as the air flows.
    fn mix(&mut self, world: &World, grids: &mut Grids) {
        for grid in grids.iter_mut() {
            for (_, level) in grid.levels.iter_mut() {
                mix_step(&mut level.atmos, &level.tile_map);
            }
        }
        let defs = world.resource::<Defs>();
        for grid in grids.iter_mut() {
            let (lowest, highest) = (grid.levels.lowest(), grid.levels.highest());
            for lower_z in lowest..highest {
                let tiles = self.air_openings(grid, defs, lower_z).to_vec();
                let Some((low, high)) = grid.levels.pair_mut(lower_z) else {
                    continue;
                };
                for tile in tiles {
                    let (a, b) = (&mut low.atmos, &mut high.atmos);
                    mix_across(a, &low.tile_map, tile, b, &high.tile_map, tile);
                }
            }
        }
        let links = grids.docks.links().to_vec();
        for link in links {
            if let Some((p, c)) = grids.pair_mut(link.parent.grid, link.child.grid) {
                let (Some(p), Some(c)) = (p.level_mut(link.parent.z), c.level_mut(link.child.z))
                else {
                    continue;
                };
                let (a, b) = (&mut p.atmos, &mut c.atmos);
                mix_across(
                    a,
                    &p.tile_map,
                    link.parent.tile,
                    b,
                    &c.tile_map,
                    link.child.tile,
                );
            }
        }
    }
}

/// The atmosphere system: `AtmosphereState::run` on its ticks, the air
/// openings it found kept between them.
pub fn atmosphere_system(world: &mut World, mut state: Local<AtmosphereState>) {
    with_grids(world, |world, grids| state.run(world, grids));
}

#[cfg(test)]
mod tests {
    use crate::game::demo_levels::UPPER_DECK_HOLE;
    use crate::game::test_support::*;

    /// Pressure at `(x, y)` on level `z` of the demo station.
    fn pressure(engine: &GameEngine, x: u16, y: u16, z: i16) -> u64 {
        let level = engine.grids().primary().level(z).unwrap();
        level.atmos.mix(x, y).pressure_pa()
    }

    #[test]
    fn air_flows_down_through_a_hole_but_not_through_a_floor() {
        let mut engine = GameEngine::new_demo_scene();
        let (hx, hy) = UPPER_DECK_HOLE.min;
        // Empty the upper deck's air around the hole and at a far corner.
        for (x, y) in [(hx, hy), (68, 76)] {
            let level = engine.grids_mut().primary_mut().level_mut(1).unwrap();
            level
                .atmos
                .set_mix(x, y, crate::game::atmosphere::GasMix::empty())
                .unwrap();
        }
        let below = pressure(&engine, hx, hy, 0);
        let far_below = pressure(&engine, 68, 76, 0);
        engine.tick();
        assert!(pressure(&engine, hx, hy, 1) > 0, "air came up the hole");
        assert!(
            pressure(&engine, hx, hy, 0) < below,
            "and left the level below"
        );
        assert_eq!(pressure(&engine, 68, 76, 0), far_below, "floor holds");
    }
}
