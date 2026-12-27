//! The recharger: what it takes, what it charges and when.

use super::*;
use crate::game::engine::GameEngine;
use crate::game::equipment::outside::storage_def;
use crate::game::equipment::Contents;
use crate::game::guns::{GunLoad, Rounds};
use crate::game::spawn_with_id;
use crate::game::world::{SubfloorKind, SubfloorSet, TileKind};

const PISTOL: u16 = 85;
const TASER: u16 = 86;
const MAGAZINE: u16 = 88;
const CELL: u16 = 89;

/// The demo station's recharger (`demo_scene/station.rs`).
const AT: (u16, u16) = (114, 100);

/// The demo, with its recharger's unit, emptied.
fn demo() -> (GameEngine, Entity) {
    let mut engine = GameEngine::new_demo_scene();
    let at = Position::primary(AT.0, AT.1);
    assert_eq!(
        engine.tile_map().tile(AT.0, AT.1),
        Some(TileKind::Recharger)
    );
    let unit = storage::unit_at(&engine.ecs, at).expect("a recharger holds things");
    engine.ecs.entity_mut(unit).insert(Contents(Vec::new()));
    (engine, unit)
}

fn put(engine: &mut GameEngine, unit: Entity, kind: u16) -> Entity {
    let item = engine.ecs.resource::<Defs>().new_item(kind, 1);
    let item = spawn_with_id(&mut engine.ecs, item);
    let mut held = contents(&engine.ecs, unit).to_vec();
    held.push(item);
    engine.ecs.entity_mut(unit).insert(Contents(held));
    item
}

fn beat(engine: &GameEngine) -> u64 {
    u64::from(engine.defs().tile(TileKind::Recharger).recharge_ticks)
}

fn run(engine: &mut GameEngine, ticks: u64) {
    for _ in 0..ticks {
        engine.tick();
    }
}

#[test]
fn it_fills_a_cell_a_shot_a_beat_and_stops_when_full() {
    let (mut engine, unit) = demo();
    let cell = put(&mut engine, unit, CELL);
    engine.ecs.entity_mut(cell).insert(Rounds(7));
    let beat = beat(&engine);
    run(&mut engine, beat);
    assert_eq!(ammo::rounds(&engine.ecs, cell), Some(8));
    run(&mut engine, beat * 4);
    assert_eq!(ammo::rounds(&engine.ecs, cell), Some(10), "never past full");
}

#[test]
fn it_charges_the_cell_in_a_taser() {
    let (mut engine, unit) = demo();
    let taser = put(&mut engine, unit, TASER);
    let load = |fed| GunLoad {
        fed,
        chambered: false,
        clip: None,
    };
    engine.ecs.entity_mut(taser).insert(load(Some(0)));
    let beat = beat(&engine);
    run(&mut engine, beat);
    assert_eq!(
        ammo::gun_load(&engine.ecs, taser).unwrap().fed,
        Some(1),
        "a shot back"
    );
    engine.ecs.entity_mut(taser).insert(load(None));
    run(&mut engine, beat);
    assert_eq!(
        ammo::gun_load(&engine.ecs, taser).unwrap().fed,
        None,
        "no cell in it, nothing to charge"
    );
}

#[test]
fn rounds_are_never_charged() {
    let (mut engine, unit) = demo();
    let magazine = put(&mut engine, unit, MAGAZINE);
    engine.ecs.entity_mut(magazine).insert(Rounds(3));
    let beat = beat(&engine);
    run(&mut engine, beat);
    assert_eq!(ammo::rounds(&engine.ecs, magazine), Some(3));
}

#[test]
fn without_power_it_does_nothing() {
    let (mut engine, unit) = demo();
    let cell = put(&mut engine, unit, CELL);
    engine.ecs.entity_mut(cell).insert(Rounds(2));
    // Take up the cables round it.
    let map = engine.tile_map_mut();
    for (x, y) in [(114, 99), (115, 100), (114, 101), (113, 100), (114, 100)] {
        let _ = map.set_laid(x, y, SubfloorSet::EMPTY);
        assert!(!map.laid(x, y).contains(SubfloorKind::Cable));
    }
    let beat = beat(&engine);
    run(&mut engine, beat * 2);
    assert_eq!(ammo::rounds(&engine.ecs, cell), Some(2));
}

#[test]
fn it_takes_tasers_and_cells_but_not_pistols() {
    let (engine, unit) = demo();
    let defs = engine.defs();
    let storage = storage_def(&engine.ecs, unit);
    let admits = |kind| storage.unwrap().admits(defs.item(kind).unwrap());
    assert!(admits(TASER) && admits(CELL));
    assert!(!admits(PISTOL) && !admits(MAGAZINE));
}
