//! Tests of battery banks: filling, emptying, running dry, breaking and
//! saving.

use super::*;
use crate::game::defs::Defs;
use crate::game::power::fuel::ReactorFuel;
use crate::game::test_support::*;
use crate::game::world::{Decoration, SubfloorKind, TileKind, TileMap};
use bevy_ecs::entity::Entity;

const DEF: BatteryDef = BatteryDef {
    capacity: 100,
    max_charge_rate: 10,
    max_discharge_rate: 20,
};
const BANK: (u16, u16) = (6, 4);

/// A cable along y = 5 (x 2..=6) with a machine (draws 8) at (3, 4), a
/// scrubber (1) at (4, 4), an empty bank at [`BANK`] and a reactor (20)
/// below, at (4, 7).
fn station() -> (GameEngine, Entity) {
    let mut map = TileMap::filled(12, 12, TileKind::Floor);
    for x in 2..=6 {
        map.lay(x, 5, SubfloorKind::Cable).unwrap();
    }
    map.set_tile(3, 4, TileKind::Machine).unwrap();
    map.set_tile(4, 4, TileKind::Scrubber).unwrap();
    map.set_tile(BANK.0, BANK.1, TileKind::Battery).unwrap();
    let mut engine = GameEngine::new(map);
    weaken_reactors(&mut engine);
    let reactor = engine.spawn_with_id((Position::primary(4, 7), Decoration { kind: 1 }));
    (engine, reactor)
}

fn charge(engine: &GameEngine) -> u32 {
    let charges = &engine.base_level().batteries;
    charges.get(&BANK).copied().unwrap_or(0)
}

fn set_charge(engine: &mut GameEngine, charge: u32) {
    engine.base_level_mut().batteries.insert(BANK, charge);
}

fn set_fuel(engine: &mut GameEngine, reactor: Entity, fuel: u32) {
    engine.ecs.entity_mut(reactor).insert(ReactorFuel(fuel));
}

/// Plain banks holding `charges`.
fn banks(charges: &[u32]) -> Vec<(BatteryDef, u32)> {
    charges.iter().map(|&c| (DEF, c)).collect()
}

#[test]
fn banks_fill_and_empty_by_their_rates_first_come_first_served() {
    assert_eq!(settle(&banks(&[0, 0]), 25, 10, 10), [10, 5]);
    assert_eq!(
        settle(&banks(&[95, 0]), 25, 10, 10),
        [100, 10],
        "up to full"
    );
    assert_eq!(settle(&banks(&[50, 50]), 0, 30, 30), [30, 40]);
    assert_eq!(
        settle(&banks(&[5, 50]), 0, 25, 25),
        [0, 30],
        "down to empty"
    );
    assert_eq!(settle(&banks(&[50]), 20, 20, 20), [50], "even");
    // 4 over, but only because the next consumer in line needs 8.
    assert_eq!(settle(&banks(&[0]), 20, 24, 16), [0]);
}

#[test]
fn surplus_fills_a_bank_up_to_its_capacity_the_same_every_run() {
    let run = || {
        let (mut engine, _) = station();
        for _ in 0..5 {
            engine.tick();
        }
        engine
    };
    let mut engine = run();
    let def = engine.defs().battery();
    // 20 supplied, 9 drawn: 11 over, more than it takes.
    assert_eq!(charge(&engine), 5 * def.max_charge_rate);
    let net = &engine.power_status().networks[0];
    assert_eq!(net.flow, i64::from(def.max_charge_rate));
    assert_eq!((net.stored, net.storage), (charge(&engine), def.capacity));
    assert_eq!((net.supply, net.demand), (20, 9), "a bank asks for nothing");
    assert_eq!(engine.canonical_hash(), run().canonical_hash());
    set_charge(&mut engine, def.capacity - 3);
    engine.tick();
    engine.tick();
    assert_eq!(charge(&engine), def.capacity);
}

#[test]
fn a_bank_carries_the_network_until_it_is_dry_and_refuelling_fills_it() {
    let (mut engine, reactor) = station();
    set_fuel(&mut engine, reactor, 0);
    set_charge(&mut engine, 3 * 9);
    for left in [18, 9, 0] {
        engine.tick();
        // The machine and the scrubber (life support) both run.
        assert_eq!(engine.power_status().powered, [(3, 4), (4, 4)]);
        assert_eq!(charge(&engine), left);
    }
    assert_eq!(engine.power_status().networks[0].flow, -9);
    engine.tick();
    assert!(engine.power_status().powered.is_empty(), "dry and dark");
    assert_eq!(engine.power_status().networks[0].flow, 0);
    set_fuel(&mut engine, reactor, 1000);
    engine.tick();
    assert_eq!(engine.power_status().powered.len(), 2, "power is back");
    assert_eq!(charge(&engine), engine.defs().battery().max_charge_rate);
}

#[test]
fn a_bank_gives_no_more_than_its_rate() {
    let (mut engine, reactor) = station();
    set_fuel(&mut engine, reactor, 0);
    let most = engine.defs().battery().max_discharge_rate;
    // Three more machines: 33 asked for, 20 to be had.
    let map = &mut engine.base_level_mut().tile_map;
    for (x, y) in [(2, 4), (5, 4), (2, 6)] {
        map.set_tile(x, y, TileKind::Machine).unwrap();
    }
    set_charge(&mut engine, 1000);
    engine.tick();
    // Two machines and the scrubber: 17, and no third machine.
    assert_eq!(engine.power_status().powered.len(), 3);
    assert_eq!(charge(&engine), 1000 - 17);
    assert!(17 <= most);
}

#[test]
fn a_bank_taken_away_loses_its_charge() {
    let (mut engine, _) = station();
    set_charge(&mut engine, 500);
    let (x, y) = BANK;
    let map = &mut engine.base_level_mut().tile_map;
    map.set_tile(x, y, TileKind::Floor).unwrap();
    engine.tick();
    assert!(engine.base_level().batteries.is_empty());
}

#[test]
fn a_save_keeps_the_charge_and_loading_spends_none() {
    let (mut engine, reactor) = station();
    set_fuel(&mut engine, reactor, 0);
    set_charge(&mut engine, 500);
    engine.tick();
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    assert_eq!(charge(&loaded), 491);
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    loaded.tick();
    engine.tick();
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    assert_eq!(loaded.power_status(), engine.power_status());
    set_charge(&mut engine, 499);
    assert_ne!(loaded.canonical_hash(), engine.canonical_hash());
}

#[test]
fn a_save_with_charge_where_no_bank_is_is_refused() {
    let (mut engine, _) = station();
    engine.base_level_mut().batteries.insert((1, 1), 5);
    assert!(GameEngine::from_sim_state(&engine.sim_state()).is_err());
    engine.base_level_mut().batteries.clear();
    set_charge(&mut engine, Defs::builtin().battery().capacity + 1);
    assert!(GameEngine::from_sim_state(&engine.sim_state()).is_err());
}

#[test]
fn the_tooltip_tells_how_full_a_bank_is() {
    let (mut engine, _) = station();
    engine.tick();
    set_charge(&mut engine, 6000);
    let look = engine.look_at(BANK.0, BANK.1).unwrap();
    assert_eq!(look.battery.unwrap().label(), "Charge 50%, filling");
    assert!(engine.look_at(3, 4).unwrap().battery.is_none());
}
