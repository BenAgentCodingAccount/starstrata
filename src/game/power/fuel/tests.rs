//! Tests of reactor fuel: burning, running dry, loading, and crew
//! refuelling a reactor unasked.

use super::*;
use crate::game::defs::Stat;
use crate::game::equipment::{Contents, Equipment};
use crate::game::jobs::board::SUPPLY_LOOK_TICKS;
use crate::game::jobs::{JobAssignment, JobKind};
use crate::game::test_support::*;
use crate::game::world::{SubfloorKind, TileKind, TileMap};
use crate::game::GameEngine;

const ROD: u16 = 95;

/// A cable along y = 5 (x 2..=6), a machine on it at (3, 4) and a reactor
/// below it at (4, 6), on the 2 x 2 tiles (4..=5, 5..=6)... its anchor's
/// footprint goes up from (4, 6). The reactor is a weak one, of 20 power.
fn powered_room() -> (GameEngine, Entity) {
    let mut map = TileMap::filled(12, 12, TileKind::Floor);
    for x in 2..=6 {
        map.lay(x, 5, SubfloorKind::Cable).unwrap();
    }
    map.set_tile(3, 4, TileKind::Machine).unwrap();
    let mut engine = GameEngine::new(map);
    // Air to breathe: crew keep out of a room without.
    let level = engine.base_level_mut();
    level.atmos = crate::game::atmosphere::Atmosphere::new_filled(&level.tile_map);
    let reactor = engine.spawn_with_id((Position::primary(4, 7), Decoration { kind: 1 }));
    let whole = engine.defs().power_output(1);
    let mut weak = StatOverrides::default();
    weak.set(Stat::PowerOutputMult, i64::from(20_000u32.div_ceil(whole)));
    engine.ecs.entity_mut(reactor).insert(weak);
    engine.tick();
    assert_eq!(engine.power_status().powered.len(), 1, "it runs");
    (engine, reactor)
}

/// Someone able to carry, at `(x, y)`.
fn person(engine: &mut GameEngine, x: u16, y: u16) -> Entity {
    spawn_crew_at(engine, x, y);
    let who = crew_entity_at(engine, x, y).unwrap();
    engine.ecs.entity_mut(who).insert(Equipment::default());
    who
}

fn def(engine: &GameEngine) -> FuelDef {
    fuel_def(engine.defs(), 1).expect("the reactor burns fuel")
}

fn left(engine: &GameEngine, reactor: Entity) -> u32 {
    engine.ecs.get::<ReactorFuel>(reactor).unwrap().0
}

fn powered(engine: &GameEngine) -> bool {
    !engine.power_status().powered.is_empty()
}

#[test]
fn a_reactor_starts_full_and_burns_what_is_drawn_of_it() {
    // The machine draws 8 of its 20: 400 of every 1000 ticks' fuel.
    let (mut engine, reactor) = powered_room();
    let def = def(&engine);
    for _ in 0..99 {
        engine.tick();
    }
    assert_eq!(
        left(&engine, reactor),
        def.capacity - 40 * def.burn_per_tick
    );
    let (mut again, other) = powered_room();
    for _ in 0..99 {
        again.tick();
    }
    assert_eq!(
        left(&again, other),
        left(&engine, reactor),
        "the same every run"
    );
    assert_eq!(again.canonical_hash(), engine.canonical_hash());
}

#[test]
fn an_idle_reactor_burns_a_little_and_a_loaded_one_all_its_rate() {
    let burnt = |machines: &[u16]| {
        let (mut engine, reactor) = powered_room();
        let map = &mut engine.base_level_mut().tile_map;
        map.set_tile(3, 4, TileKind::Floor).unwrap();
        for &x in machines {
            map.set_tile(x, 4, TileKind::Machine).unwrap();
        }
        engine.ecs.entity_mut(reactor).insert(ReactorFuel(1000));
        for _ in 0..100 {
            engine.tick();
        }
        1000 - left(&engine, reactor)
    };
    assert_eq!(burnt(&[]), 20, "idle_pct");
    assert_eq!(burnt(&[2, 3, 6]), 100, "24 of 20 drawn: no more than all");
}

#[test]
fn the_same_fuel_burns_whether_saved_midway_or_not() {
    let (mut engine, reactor) = powered_room();
    let id = engine.ecs.get::<crate::game::world::PersistId>(reactor);
    let id = id.unwrap().0;
    for _ in 0..7 {
        engine.tick();
    }
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    for _ in 0..50 {
        engine.tick();
        loaded.tick();
    }
    let other = crate::game::persist_index::by_id(&loaded.ecs, id).unwrap();
    assert_eq!(left(&loaded, other), left(&engine, reactor));
}

#[test]
fn a_reactor_out_of_fuel_puts_out_nothing() {
    let (mut engine, reactor) = powered_room();
    engine.ecs.entity_mut(reactor).insert(ReactorFuel(1));
    engine.tick();
    assert!(powered(&engine), "the last of it still burns");
    for _ in 0..3 {
        engine.tick();
    }
    assert_eq!(left(&engine, reactor), 0);
    assert!(!powered(&engine), "dry");
    assert_eq!(engine.power_status().networks[0].supply, 0);
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    loaded.tick();
    assert!(!powered(&loaded), "still dry after a load");
}

#[test]
fn only_whole_rods_that_fit_go_in() {
    let (mut engine, reactor) = powered_room();
    let def = def(&engine);
    let player = person(&mut engine, 1, 1);
    let room = def.capacity - def.per_item - 100;
    engine.ecs.entity_mut(reactor).insert(ReactorFuel(room));
    give(&mut engine, player, ROD, 3);
    let stack = crate::game::equipment::carried(&engine.ecs, player)
        .into_iter()
        .find(|c| {
            engine
                .ecs
                .get::<Item>(c.item)
                .is_some_and(|i| i.item_type_id == ROD)
        })
        .unwrap()
        .item;
    assert_eq!(takes(&engine.ecs, reactor, stack), 1);
    assert_eq!(load(&mut engine.ecs, player, reactor, stack), 1);
    assert_eq!(left(&engine, reactor), room + def.per_item);
    assert_eq!(held(&engine, player, ROD), 2);
    assert_eq!(takes(&engine.ecs, reactor, stack), 0, "full but for a part");
}

#[test]
fn idle_crew_bring_fuel_and_the_power_comes_back() {
    let (mut engine, reactor) = powered_room();
    engine.release_player();
    let def = def(&engine);
    engine.ecs.entity_mut(reactor).insert(ReactorFuel(0));
    engine.tick();
    assert!(!powered(&engine));
    let fuel = fuel_in_store(&mut engine);
    let who = person(&mut engine, 1, 9);
    for _ in 0..SUPPLY_LOOK_TICKS {
        engine.tick();
    }
    let job = engine.ecs.get::<JobAssignment>(who).map(|a| a.job);
    assert!(
        matches!(job, Some(JobKind::RefuelReactor { count: 3, .. })),
        "{job:?}"
    );
    for _ in 0..600 {
        if powered(&engine) {
            break;
        }
        engine.tick();
    }
    assert!(powered(&engine), "refuelled");
    assert!(left(&engine, reactor) > def.capacity - 2 * def.burn_per_tick - 1000);
    assert_eq!(engine.ecs.get::<Item>(fuel).map(|i| i.stack_count), Some(1));
    assert_eq!(held(&engine, who, ROD), 0);
    engine.tick();
    assert!(engine.ecs.get::<JobAssignment>(who).is_none(), "done");
}

#[test]
fn e_with_fuel_in_hand_loads_the_reactor_ahead() {
    let (mut engine, reactor) = powered_room();
    engine.ecs.entity_mut(reactor).insert(ReactorFuel(0));
    let player = person(&mut engine, 1, 1);
    engine.set_player(player);
    give(&mut engine, player, ROD, 1);
    // Stand west of the reactor's footprint, facing it.
    let at = Position::primary(3, 7);
    engine.ecs.entity_mut(player).insert((at, Heading::E));
    engine.enqueue(PlayerCommand::Interact);
    engine.tick();
    assert_eq!(held(&engine, player, ROD), 0);
    assert!(left(&engine, reactor) > 0);
    engine.tick();
    assert!(powered(&engine));
}

/// Four rods in storage at (9, 9).
fn fuel_in_store(engine: &mut GameEngine) -> Entity {
    let map = &mut engine.base_level_mut().tile_map;
    map.set_tile(9, 9, TileKind::Storage).unwrap();
    crate::game::storage::spawn_units(&mut engine.ecs);
    let unit = crate::game::storage::unit_at(&engine.ecs, Position::primary(9, 9)).unwrap();
    let fuel = engine.defs().new_item(ROD, 4);
    let fuel = engine.spawn_with_id(fuel);
    engine.ecs.entity_mut(unit).insert(Contents(vec![fuel]));
    fuel
}

#[test]
fn crew_go_in_good_time_and_the_player_is_warned_if_nobody_has() {
    use crate::game::view::AlertKind;
    let (mut engine, reactor) = powered_room();
    engine.release_player();
    fuel_in_store(&mut engine);
    let who = person(&mut engine, 1, 9);
    let def = def(&engine);
    let warned = |e: &GameEngine| e.alerts().iter().any(|a| a.kind == AlertKind::LowFuel);
    let going = |e: &GameEngine| e.ecs.get::<JobAssignment>(who).is_some();
    let mut at = |fuel: u32| {
        for _ in 0..SUPPLY_LOOK_TICKS {
            engine.ecs.entity_mut(reactor).insert(ReactorFuel(fuel));
            engine.tick();
        }
        (warned(&engine), going(&engine))
    };
    assert_eq!(at(def.refuel_below + 1), (false, false));
    assert_eq!(at(def.refuel_below - 1), (false, true), "in good time");
    assert_eq!(at(def.urgent_below - 1), (true, true), "still not done");
}

/// The demo's reactors all start full, so they run low together.
#[test]
fn a_few_reactors_are_refuelled_at_a_time_until_they_are_nearly_out() {
    let trips = |fuel: fn(&FuelDef) -> u32| {
        let mut engine = GameEngine::new_demo_scene();
        engine.release_player();
        let fuelled: Vec<Entity> = read::with::<Decoration>(&engine.ecs)
            .map(|(e, _)| e.id())
            .filter(|&e| fuel_of(&engine.ecs, e).is_some())
            .collect();
        for e in fuelled {
            let (_, def) = fuel_of(&engine.ecs, e).unwrap();
            engine.ecs.entity_mut(e).insert(ReactorFuel(fuel(&def)));
        }
        for _ in 0..SUPPLY_LOOK_TICKS {
            engine.tick();
        }
        read::with::<JobAssignment>(&engine.ecs)
            .filter(|(_, a)| matches!(a.job, JobKind::RefuelReactor { .. }))
            .count()
    };
    assert_eq!(trips(|def| def.refuel_below - 100), 2);
    assert!(trips(|def| def.urgent_below - 100) > 2);
}
