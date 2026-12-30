//! The demo's grids are fully lit and have power to spare: all but the
//! derelict, dark until someone refuels its reactor.

use crate::game::objects::object_at;
use crate::game::world::{Position, TileKind};
use crate::game::GameEngine;

/// The darkest any walkable tile of the demo may be.
const MIN_LIGHT: u8 = 7;

/// The morgue is dim, but nobody is in the dark there.
const MIN_MORGUE_LIGHT: u8 = 2;

#[test]
fn every_walkable_tile_of_every_grid_is_lit() {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    let defs = engine.defs().clone();
    let mut dark = Vec::new();
    let derelict = super::derelict::derelict(&engine);
    for grid in engine.grids().iter().filter(|g| g.id != derelict) {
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
                    let morgue = &crate::game::demo_scene::morgue::MORGUE_PLAN;
                    let in_morgue = z == -1 && morgue.tiles().any(|t| (t.0, t.1) == (x, y));
                    let least = match in_morgue {
                        true => MIN_MORGUE_LIGHT,
                        false => MIN_LIGHT,
                    };
                    if lit < least {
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

/// Whether the airlock's pump, off until somebody goes out, is at `(x, y)`.
fn off_at(map: &crate::game::world::TileMap, x: u16, y: u16) -> bool {
    map.tile(x, y) == Some(TileKind::GasPump) && !crate::game::switching::is_on(map, x, y)
}

#[test]
fn every_light_and_machine_is_powered_with_power_to_spare() {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    let derelict = super::derelict::derelict(&engine);
    for grid in engine.grids().iter().filter(|g| g.id != derelict) {
        // The pumps of the station's two airlocks.
        let off = 2 * u16::from(grid.id == crate::game::GridId::PRIMARY);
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
                    net.powered_machines + off,
                    net.machines,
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

/// Every vent, intake, air supply and oxygen generator in the demo has power, and there are
/// some on each level of the station that people use.
#[test]
fn every_life_support_tile_has_power() {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    let mut levels = Vec::new();
    for g in engine.grids().iter() {
        for (z, level) in g.levels.iter() {
            for y in 0..level.tile_map.height() {
                for x in 0..level.tile_map.width() {
                    let kind = level.tile_map.tile(x, y).unwrap();
                    let piped = crate::game::pipes::MOVERS.contains(&kind);
                    if off_at(&level.tile_map, x, y) {
                        continue;
                    }
                    if !piped && engine.defs().tile(kind).life_support.is_none() {
                        continue;
                    }
                    let powered = level.power.powered.binary_search(&(x, y)).is_ok();
                    assert!(
                        powered,
                        "grid {:?} level {z}: {kind:?} at ({x}, {y}) has no power",
                        g.id
                    );
                    levels.push((g.id, z));
                }
            }
        }
    }
    levels.dedup();
    let station = engine.grids().primary().id;
    for z in [-1, 0, 1] {
        assert!(levels.contains(&(station, z)), "level {z} has life support");
    }
}

/// The demo's life support keeps the station's air good for its crew: five
/// minutes in, nobody is short of breath, nowhere on the station is the
/// air bad, and the carbon dioxide where it is worst (the busy main
/// corridor) is far below what hurts. (Over the first 40 minutes, while
/// the reactors have fuel, the worst stays about 1.5 kPa.)
#[test]
fn the_stations_air_stays_good() {
    let mut engine = GameEngine::new_demo_scene();
    for _ in 0..3000 {
        engine.tick();
    }
    let defs = engine.defs().clone();
    let first_tier = u64::from(defs.medical.breathing.hypercapnia[0].0);
    for (z, level) in engine.grids().primary().levels.iter() {
        for y in 0..level.tile_map.height() {
            for x in 0..level.tile_map.width() {
                let mix = level.atmos.air_at(&level.tile_map, x, y);
                let bad = crate::game::look::BadAir::of(&defs, &mix);
                assert_eq!(bad, None, "level {z} ({x}, {y}): {mix:?}");
                let co2 = mix.partial_pa(crate::game::atmosphere::Gas::CO2);
                assert!(co2 < first_tier / 2, "level {z} ({x}, {y}): {co2} Pa");
            }
        }
    }
    let mut bodies = engine.ecs.query::<&crate::game::medical::Body>();
    for body in bodies.iter(&engine.ecs) {
        assert_eq!(body.oxy, 0, "short of breath");
    }
}

/// What the station starts with, in its reactors and its stores, lasts it
/// about two hours of play as it is used at first.
#[test]
fn the_station_starts_with_two_hours_of_fuel() {
    use crate::game::power::fuel::{burn_permille, fuel_def};
    use crate::game::world::Decoration;
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    let reactors: Vec<_> = crate::game::read::with::<Decoration>(&engine.ecs)
        .filter(|(e, _)| e.get::<Position>().is_some_and(|p| p.grid.0 == 0))
        .filter_map(|(_, d)| fuel_def(engine.defs(), d.kind))
        .collect();
    assert_eq!(
        reactors.len(),
        1 + crate::game::demo_levels::HALL_REACTORS.len()
    );
    let stock = crate::game::demo_scene::STOCK;
    let held = |kind: u16| -> u32 {
        let of_kind = stock.iter().filter(|s| s.2 == kind);
        of_kind.map(|s| u32::from(s.3)).sum()
    };
    let def = reactors[0];
    let (x, y) = crate::game::demo_scene::STATION_REACTOR;
    let rate = burn_permille(engine.grids(), Position::primary(x, y), &def);
    let has = reactors.len() as u32 * def.capacity + held(def.item) * def.per_item;
    let ticks = u64::from(has) * 1000 / u64::from(rate) / reactors.len() as u64;
    assert!(
        (66_000..=100_000).contains(&ticks),
        "{} minutes",
        ticks / 600
    );
    // Three or four of the five are enough.
    let power = &engine.grids().primary().level(0).unwrap().power;
    let used = power.networks.iter().map(|n| n.demand).max().unwrap();
    let one = engine.defs().power_output(1);
    assert!((3..=4).contains(&used.div_ceil(one)), "{used} drawn");
}

/// Every vent of the demo gives air from a pipe an air supply feeds, and
/// every intake's pipe goes back to one.
#[test]
fn every_vent_and_intake_is_piped_to_an_air_supply() {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    let mut found = [0, 0];
    for grid in engine.grids().iter() {
        let of = |kind| grid.pipes.devices.iter().filter(move |d| d.kind == kind);
        for vent in of(TileKind::AirVent) {
            let fed = of(TileKind::AirSupply).any(|s| s.to == vent.from);
            assert!(fed, "{} level {}: {:?}", grid.name, vent.z, vent.at);
            found[0] += 1;
        }
        for intake in of(TileKind::AirIntake) {
            let back = of(TileKind::AirSupply).any(|s| s.from == intake.to);
            assert!(back, "{} level {}: {:?}", grid.name, intake.z, intake.at);
            found[1] += 1;
        }
    }
    assert!(found[0] > 5 && found[1] > 10, "{found:?}");
}
