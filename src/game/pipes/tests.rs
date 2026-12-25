//! Tests of pipes: runs joining and parting, tanks, pumps, valves, risers,
//! and saves.

use super::*;
use crate::game::atmosphere::Atmosphere;
use crate::game::level::{Level, Levels};
use crate::game::world::{Decoration, Heading, Position, SubfloorKind, TileMap, TileState};
use crate::game::GameEngine;

const BLUE: SubfloorKind = SubfloorKind::Pipe1;
const GREEN: SubfloorKind = SubfloorKind::Pipe2;

/// A walled 16 x 10 room full of air: a pump at (4, 5) facing east with a
/// powered cable over it, blue pipe from (5, 5) to (9, 5), a valve at
/// (10, 5) facing east, blue pipe on to (13, 5) and a tank at (14, 5).
fn plant() -> GameEngine {
    let mut map = TileMap::filled(16, 10, TileKind::Floor);
    for x in 0..16 {
        for y in 0..10 {
            if x == 0 || y == 0 || x == 15 || y == 9 {
                map.set_tile(x, y, TileKind::Wall).unwrap();
            }
        }
    }
    for x in (5..10).chain(11..14) {
        map.lay(x, 5, BLUE).unwrap();
    }
    for x in 2..6 {
        map.lay(x, 4, SubfloorKind::Cable).unwrap();
    }
    for (x, kind) in [
        (4, TileKind::GasPump),
        (10, TileKind::PipeValve),
        (14, TileKind::GasTank),
    ] {
        map.set_tile(x, 5, kind).unwrap();
        map.set_heading(x, 5, Heading::E).unwrap();
    }
    let mut engine = GameEngine::new(map);
    let level = engine.base_level_mut();
    level.atmos = Atmosphere::new_filled(&level.tile_map);
    engine.spawn_with_id((Position::primary(2, 3), Decoration { kind: 1 }));
    engine
}

fn run(engine: &mut GameEngine, ticks: u32) {
    for _ in 0..ticks {
        engine.tick();
    }
}

fn pipes(engine: &GameEngine) -> &Pipes {
    &engine.grids().iter().next().unwrap().pipes
}

fn kpa(engine: &GameEngine, x: u16, layer: u8) -> u64 {
    let net = pipes(engine).net_at(0, (x, 5), layer).expect("a pipe");
    net.pressure_pa(&engine.defs().pipes) / 1000
}

fn valve(engine: &mut GameEngine, on: bool) {
    let state = TileState::Machine { on };
    engine.tile_map_mut().set_state(10, 5, state).unwrap();
}

/// All the gas there is, in the air and in pipes.
fn all_gas(engine: &GameEngine) -> u64 {
    let air: u64 = engine
        .base_level()
        .atmos
        .amounts
        .iter()
        .flatten()
        .map(|&n| u64::from(n))
        .sum();
    air + pipes(engine)
        .nets
        .iter()
        .map(|n| n.gas.total())
        .sum::<u64>()
}

#[test]
fn a_pump_fills_pipes_from_the_room_and_a_valve_holds_them_apart() {
    let mut engine = plant();
    valve(&mut engine, false);
    let before = all_gas(&engine);
    run(&mut engine, 200);
    assert_eq!((kpa(&engine, 7, 1), kpa(&engine, 12, 1)), (500, 0));
    assert_eq!(pipes(&engine).nets.len(), 2);
    engine.switch_machine(Position::primary(4, 5), false);
    valve(&mut engine, true);
    run(&mut engine, 200);
    let both = (kpa(&engine, 7, 1), kpa(&engine, 12, 1));
    assert!(
        both.0 > 10 && both.0 < 50 && both.0.abs_diff(both.1) <= 3,
        "{both:?}"
    );
    assert_eq!(all_gas(&engine), before, "none made, none lost");
}

#[test]
fn a_pump_does_nothing_without_power_or_switched_off() {
    let mut engine = plant();
    engine.switch_machine(Position::primary(4, 5), false);
    run(&mut engine, 50);
    assert_eq!(kpa(&engine, 7, 1), 0);
    engine.switch_machine(Position::primary(4, 5), true);
    engine
        .tile_map_mut()
        .set_laid(3, 4, Default::default())
        .unwrap();
    engine
        .tile_map_mut()
        .set_laid(2, 4, Default::default())
        .unwrap();
    run(&mut engine, 50);
    assert_eq!(kpa(&engine, 7, 1), 0);
}

#[test]
fn a_cut_pipe_keeps_what_is_in_each_half_and_lets_the_cut_out() {
    let mut engine = plant();
    valve(&mut engine, false);
    run(&mut engine, 200);
    engine.switch_machine(Position::primary(4, 5), false);
    let before = all_gas(&engine);
    engine
        .tile_map_mut()
        .set_laid(7, 5, Default::default())
        .unwrap();
    engine.tick();
    assert!(pipes(&engine).net_at(0, (7, 5), 1).is_none());
    assert_eq!((kpa(&engine, 5, 1), kpa(&engine, 9, 1)), (500, 500));
    assert_eq!(all_gas(&engine), before);
}

#[test]
fn layers_cross_without_mixing_and_a_fitting_joins_the_one_it_is_set_to() {
    let mut engine = plant();
    engine.tile_map_mut().lay(5, 5, GREEN).unwrap();
    let pump = Position::primary(4, 5);
    engine.set_fitting(pump, SetFitting::To(Some(2)));
    engine.set_fitting(pump, SetFitting::Kpa(200));
    run(&mut engine, 200);
    assert_eq!((kpa(&engine, 5, 1), kpa(&engine, 5, 2)), (0, 200));
    engine.set_fitting(pump, SetFitting::To(None));
    engine.set_fitting(pump, SetFitting::Kpa(500));
    assert!(engine.base_level().fittings.is_empty(), "as it was built");
    run(&mut engine, 20);
    assert!(kpa(&engine, 5, 1) > 0, "the lowest layer again");
}

#[test]
fn a_riser_carries_pipes_to_the_level_above() {
    let level = || {
        let mut map = TileMap::filled(6, 3, TileKind::Floor);
        map.set_tile(2, 1, TileKind::CableRiser).unwrap();
        map.lay(3, 1, GREEN).unwrap();
        Level::new(map)
    };
    let mut upper = level();
    upper.tile_map.lay(1, 1, BLUE).unwrap();
    let levels = Levels::from_levels(0, vec![level(), upper]).unwrap();
    let (nets, _) = nets::find(&levels);
    assert_eq!(nets.len(), 2, "one a layer: {nets:?}");
    for (net, layer) in nets.iter().zip([1, 2]) {
        assert!(net.nodes.iter().all(|n| n.layer == layer));
    }
    let green: Vec<_> = nets[1].nodes.iter().map(|n| (n.z, n.x)).collect();
    assert_eq!(green, [(0, 2), (0, 3), (1, 2), (1, 3)]);
}

#[test]
fn a_loaded_plant_runs_on_the_same() {
    let mut engine = plant();
    engine.set_fitting(Position::primary(4, 5), SetFitting::Kpa(300));
    run(&mut engine, 33);
    engine
        .tile_map_mut()
        .set_laid(8, 5, Default::default())
        .unwrap();
    let saved = engine.sim_state();
    let mut loaded = GameEngine::from_sim_state(&saved).expect("loads");
    run(&mut engine, 40);
    run(&mut loaded, 40);
    assert_eq!(engine.canonical_hash(), loaded.canonical_hash());
}
