//! The demo's grids are fully lit and have power to spare.

use crate::game::objects::object_at;
use crate::game::world::{Position, TileKind};
use crate::game::GameEngine;

/// The darkest any walkable tile of the demo may be.
const MIN_LIGHT: u8 = 7;

#[test]
fn every_walkable_tile_of_every_grid_is_lit() {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    let defs = engine.defs().clone();
    let mut dark = Vec::new();
    for grid in engine.grids().iter() {
        for (z, level) in grid.levels.iter() {
            let map = &level.tile_map;
            for y in 0..map.height() {
                for x in 0..map.width() {
                    let kind = map.tile(x, y).unwrap();
                    if !defs.tile(kind).walkable || matches!(kind, TileKind::Space | TileKind::Open)
                    {
                        continue;
                    }
                    let at = Position::new(grid.id, x, y, z);
                    if object_at(&engine.ecs, at).is_some() {
                        continue;
                    }
                    let lit = level.light.light(x, y).level;
                    if lit < MIN_LIGHT {
                        dark.push((grid.id.0, z, x, y, lit));
                    }
                }
            }
        }
    }
    assert!(
        dark.is_empty(),
        "dark tiles (grid, z, x, y, light): {dark:?}"
    );
}

#[test]
fn every_light_and_machine_is_powered_with_power_to_spare() {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    for grid in engine.grids().iter() {
        for (z, level) in grid.levels.iter() {
            let power = &level.power;
            for &(x, y, wall) in level.tile_map.fixtures().keys() {
                assert!(
                    power.fixture_powered(x, y, wall),
                    "grid {} level {z}: the light at ({x}, {y}, {wall:?}) has no power",
                    grid.id.0
                );
            }
            let map = &level.tile_map;
            for y in 0..map.height() {
                for x in 0..map.width() {
                    if map.tile(x, y) == Some(TileKind::Machine) {
                        assert!(
                            power.powered.contains(&(x, y)),
                            "grid {} level {z}: the machine at ({x}, {y}) has no power",
                            grid.id.0
                        );
                    }
                }
            }
            for net in &power.networks {
                assert_eq!(
                    net.powered_machines, net.machines,
                    "grid {} level {z}: a machine has no power",
                    grid.id.0
                );
                assert!(
                    net.demand * 5 <= net.supply * 4,
                    "grid {} level {z}: demand {} of supply {} leaves under 20% spare",
                    grid.id.0,
                    net.demand,
                    net.supply
                );
            }
        }
    }
}
