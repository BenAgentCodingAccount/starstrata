//! Tests of reactor faults: when they come, the heat, the alert, the
//! repair crew make unasked, and saving.

use super::*;
use crate::game::atmosphere::{Atmosphere, ROOM_TEMPERATURE};
use crate::game::equipment::{Contents, Equipment};
use crate::game::power::fuel::ReactorFuel;
use crate::game::skills::Skills;
use crate::game::test_support::*;
use crate::game::view::AlertKind;
use crate::game::world::{SubfloorKind, TileKind, TileMap};

const PARTS: u16 = 6;
const BESIDE: (u16, u16) = (3, 7);

/// A room with a cable along y = 5 (x 2..=6), a machine on it at (3, 4)
/// and a reactor below it on (4..=5, 6..=7), all in air.
fn room() -> (GameEngine, Entity) {
    let mut map = TileMap::filled(12, 12, TileKind::Floor);
    for x in 2..=6 {
        map.lay(x, 5, SubfloorKind::Cable).unwrap();
    }
    map.set_tile(3, 4, TileKind::Machine).unwrap();
    let mut engine = GameEngine::new(map);
    weaken_reactors(&mut engine);
    let level = engine.base_level_mut();
    level.atmos = Atmosphere::new_filled(&level.tile_map);
    let reactor = engine.spawn_with_id((Position::primary(4, 7), Decoration { kind: 1 }));
    engine.tick();
    (engine, reactor)
}

/// Every roll fails (a chance of one, however light the load), each tick.
fn doom(engine: &mut GameEngine) {
    let mut defs = engine.ecs.resource_mut::<Defs>();
    let reactor = defs.decorations.iter_mut().find(|d| d.kind == 1).unwrap();
    let fault = reactor.fault.as_mut().unwrap();
    (fault.every, fault.chance_ppm) = (1, u32::MAX);
}

fn faulty(engine: &GameEngine, reactor: Entity) -> bool {
    engine.ecs.get::<ReactorFault>(reactor).is_some()
}

fn temperature(engine: &GameEngine, (x, y): (u16, u16)) -> u32 {
    engine.base_level().atmos.mix(x, y).temperature
}

fn chance(engine: &mut GameEngine, reactor: Entity) -> u32 {
    with_grids(&mut engine.ecs, |world, grids| {
        let r = reactors(world);
        let r = r.iter().find(|r| r.entity == reactor).unwrap();
        let def = fault_def(world.resource::<Defs>(), 1).unwrap().clone();
        chance_ppm(world, grids, r, &def)
    })
}

#[test]
fn a_surge_heats_the_air_beside_it_raises_the_alert_and_plans_a_repair() {
    let (mut engine, reactor) = room();
    assert_eq!(engine.alerts(), []);
    assert_eq!(temperature(&engine, BESIDE), ROOM_TEMPERATURE);
    doom(&mut engine);
    engine.tick();
    assert!(faulty(&engine, reactor));
    assert!(temperature(&engine, BESIDE) > ROOM_TEMPERATURE + 1000);
    let alerts = engine.alerts();
    let kinds: Vec<_> = alerts.iter().map(|a| a.kind).collect();
    assert_eq!(kinds, [AlertKind::Fire, AlertKind::ReactorFault], "sparks");
    assert_eq!(alerts[1].at, Position::primary(4, 7));
    let plans = engine.blueprints_on(crate::game::grid::GridId::PRIMARY, 0);
    assert_eq!(plans.len(), 1);
    assert_eq!(plans[0].action, SiteAction::RepairObject(1));
    assert!(plans[0].auto);
    // It still puts out power, and stays warm for as long as it leaks.
    for _ in 0..1000 {
        engine.tick();
    }
    assert_eq!(engine.power_status().powered.len(), 1);
    assert!(temperature(&engine, BESIDE) > ROOM_TEMPERATURE + 500);
}

#[test]
fn a_fault_needs_a_running_loaded_reactor_and_is_rarer_near_an_engineer() {
    let (mut engine, reactor) = room();
    // 8 of 20 drawn.
    let def = engine.defs().decoration(1).unwrap().fault.clone().unwrap();
    let alone = def.chance_ppm * 400 / 1000;
    assert_eq!(chance(&mut engine, reactor), alone);
    spawn_crew_at(&mut engine, 2, 9);
    let who = crew_entity_at(&mut engine, 2, 9).unwrap();
    engine.ecs.entity_mut(who).insert(Skills([4, 0, 0, 0, 0]));
    assert_eq!(chance(&mut engine, reactor), alone / 5);
    // Nothing drawn: no strain, no fault.
    let map = &mut engine.base_level_mut().tile_map;
    map.set_tile(3, 4, TileKind::Floor).unwrap();
    engine.tick();
    assert_eq!(chance(&mut engine, reactor), 0);
    // Out of fuel: cold, whatever the odds.
    let (mut engine, reactor) = room();
    engine.ecs.entity_mut(reactor).insert(ReactorFuel(0));
    doom(&mut engine);
    engine.tick();
    assert!(!faulty(&engine, reactor));
}

#[test]
fn idle_crew_fetch_the_parts_and_repair_it() {
    let (mut engine, reactor) = room();
    engine.release_player();
    let map = &mut engine.base_level_mut().tile_map;
    map.set_tile(9, 9, TileKind::Storage).unwrap();
    crate::game::storage::spawn_units(&mut engine.ecs);
    let unit = crate::game::storage::unit_at(&engine.ecs, Position::primary(9, 9)).unwrap();
    let parts = engine.defs().new_item(PARTS, 2);
    let parts = engine.spawn_with_id(parts);
    engine.ecs.entity_mut(unit).insert(Contents(vec![parts]));
    spawn_crew_at(&mut engine, 1, 9);
    let who = crew_entity_at(&mut engine, 1, 9).unwrap();
    engine.ecs.entity_mut(who).insert(Equipment::default());
    let odds = engine.ecs.resource::<Defs>().decorations.clone();
    doom(&mut engine);
    engine.tick();
    assert!(faulty(&engine, reactor));
    engine.ecs.resource_mut::<Defs>().decorations = odds;
    for _ in 0..1000 {
        if !faulty(&engine, reactor) {
            break;
        }
        engine.tick();
    }
    assert!(!faulty(&engine, reactor), "repaired");
    assert!(engine.ecs.get_entity(parts).is_none(), "the parts are used");
    // Nothing is wrong but that nobody brought any food.
    let kinds: Vec<AlertKind> = engine.alerts().iter().map(|a| a.kind).collect();
    assert_eq!(kinds, [AlertKind::LowFood]);
    assert_eq!(repair_at(&engine.ecs, Position::primary(5, 6)), None);
}

#[test]
fn a_save_keeps_the_fault_and_plays_on_the_same() {
    let (mut engine, _) = room();
    doom(&mut engine);
    engine.tick();
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    assert_eq!(loaded.alerts(), engine.alerts());
    for _ in 0..50 {
        loaded.tick();
        engine.tick();
    }
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
}
