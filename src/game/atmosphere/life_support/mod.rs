//! Life support: scrubbers take carbon dioxide out of the air, oxygen
//! generators make oxygen, each on the tiles its fans reach and only while it has
//! power ([`crate::game::power::PowerStatus::powered`], from this tick's
//! `power_system`). What they do spreads with the air. What each does is
//! its tile's `life_support` in `tiles.ron` ([`LifeSupport`]).

use std::collections::BTreeMap;

use bevy_ecs::system::Local;
use bevy_ecs::world::World;

use super::{air_passes, holds_air, Atmosphere, Gas, MIX_INTERVAL};
use crate::game::defs::{Defs, LifeSupport};
use crate::game::grid::GridId;
use crate::game::level::Level;
use crate::game::schedule::{with_grids, TickCount};
use crate::game::world::TileMap;

/// Life support system: every powered life-support tile of every level
/// works on the air round it. Runs right after `power_system`, before the
/// atmosphere steps, on the ticks the gases mix ([`MIX_INTERVAL`]): a
/// machine does that many ticks' work at once, which the mixing pass then
/// spreads, as it would have spread each tick's. Each machine's reach is
/// kept until its level's tiles change.
pub fn life_support_system(world: &mut World, mut reaches: Local<Reaches>) {
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    if !tick.is_multiple_of(MIX_INTERVAL) {
        return;
    }
    with_grids(world, |world, grids| {
        let defs = world.resource::<Defs>();
        for grid in grids.iter_mut() {
            for (z, level) in grid.levels.iter_mut() {
                run(defs, level, &mut reaches, (grid.id, z));
            }
        }
    });
}

/// A life-support machine: its grid, level and tile.
type MachineAt = (GridId, i16, u16, u16);

/// The tiles a machine reaches, with the generation of its level's tiles
/// they were found on.
type Reach = (u64, Vec<(u16, u16)>);

/// The tiles each life-support machine reaches. Derived, never saved.
#[derive(Default)]
pub struct Reaches(BTreeMap<MachineAt, Reach>);

impl Reaches {
    /// The tiles `reach` steps through air from `at` on `level` of `grid`.
    fn of(
        &mut self,
        level: (GridId, i16),
        tile_map: &TileMap,
        at: (u16, u16),
        reach: u8,
    ) -> &[(u16, u16)] {
        let generation = tile_map.air_generation();
        let entry = self
            .0
            .entry((level.0, level.1, at.0, at.1))
            .or_insert_with(|| (generation, in_reach(tile_map, at, reach)));
        if entry.0 != generation {
            *entry = (generation, in_reach(tile_map, at, reach));
        }
        &entry.1
    }
}

/// One tick of the life support on `level` (of grid and z `at`), powered
/// tiles in (x, y) order.
pub fn run(defs: &Defs, level: &mut Level, reaches: &mut Reaches, at: (GridId, i16)) {
    let Level {
        tile_map,
        atmos,
        power,
        ..
    } = level;
    for &(x, y) in &power.powered {
        let Some(kind) = tile_map.tile(x, y) else {
            continue;
        };
        if let Some(support) = defs.tile(kind).life_support {
            let reach = match support {
                LifeSupport::Scrub { reach, .. } | LifeSupport::Oxygen { reach, .. } => reach,
            };
            let tiles = reaches.of(at, tile_map, (x, y), reach);
            work(atmos, tile_map, tiles, support, MIX_INTERVAL as u32);
        }
    }
}

/// What `support` does to the air round it in `ticks` ticks: on `tiles`,
/// its reach ([`in_reach`]), nearest first, until `ticks` times its
/// `per_tick` is spent. A generator fills a tile with no air at all too
/// (a room patched after a breach), at room temperature
/// ([`Atmosphere::add_gas`]); its reach never takes in space.
pub fn work(
    atmos: &mut Atmosphere,
    map: &TileMap,
    tiles: &[(u16, u16)],
    support: LifeSupport,
    ticks: u32,
) {
    match support {
        LifeSupport::Scrub { per_tick, .. } => {
            let mut left = per_tick.saturating_mul(ticks);
            for &(x, y) in tiles {
                if left == 0 {
                    break;
                }
                left -= atmos.take_gas(x, y, Gas::CO2, left);
            }
        }
        LifeSupport::Oxygen {
            per_tick, up_to_pa, ..
        } => {
            let mut left = per_tick.saturating_mul(ticks);
            for &(x, y) in tiles {
                if left == 0 {
                    break;
                }
                let air = atmos.air_at(map, x, y);
                if air.partial_pa(Gas::O2) < u64::from(up_to_pa) {
                    left -= atmos.add_gas(x, y, Gas::O2, left);
                }
            }
        }
    }
}

/// The tiles that hold air within `reach` steps of `from` through tiles
/// that hold air (never through a wall), nearest first, `from` itself
/// first; ties in the order found (west, east, north, south).
pub fn in_reach(tile_map: &TileMap, from: (u16, u16), reach: u8) -> Vec<(u16, u16)> {
    if !holds_air(tile_map, from.0, from.1) {
        return Vec::new();
    }
    let mut found = vec![from];
    let mut ring = vec![from];
    for _ in 0..reach {
        let mut next = Vec::new();
        for &(x, y) in &ring {
            let near = [
                (3, x.checked_sub(1).map(|x| (x, y))),
                (1, x.checked_add(1).map(|x| (x, y))),
                (0, y.checked_sub(1).map(|y| (x, y))),
                (2, y.checked_add(1).map(|y| (x, y))),
            ];
            for (side, beside) in near {
                let Some((nx, ny)) = beside else { continue };
                if air_passes(tile_map, x, y, side) && !found.contains(&(nx, ny)) {
                    found.push((nx, ny));
                    next.push((nx, ny));
                }
            }
        }
        ring = next;
    }
    found
}

#[cfg(test)]
mod tests;
