use super::super::tests::{aboard, count_of, lay, station, until};
use super::super::*;
use super::*;
use crate::game::medical::exposure::dressed;
use crate::game::medical::Body;
use crate::game::spacewalk::{can_stay, is_outside, is_suited};
use crate::game::world::TileKind;
use crate::game::GameEngine;

fn send_over(engine: &mut GameEngine, aim: Aim, people: u16) -> GridId {
    let ship = with_grids(&mut engine.ecs, |world, grids| {
        let who = (None, aim, people);
        launch_by(world, grids, GridId::PRIMARY, who, EntryMode::EvaBoard)
    });
    ship.expect("a way in")
}

fn crossing(engine: &GameEngine) -> bool {
    let raid = raids(&engine.ecs).first();
    raid.is_some_and(|r| matches!(r.stage, Stage::Crossing { .. }))
}

fn crew(engine: &GameEngine) -> Vec<Entity> {
    let ids = raids(&engine.ecs)[0].crew.clone();
    ids.iter()
        .filter_map(|&id| by_id(&engine.ecs, id))
        .collect()
}

fn adrift(engine: &GameEngine, who: Entity) -> Option<Drifting> {
    engine.ecs.get::<Drifting>(who).copied()
}

fn gas(engine: &GameEngine, who: Entity) -> u64 {
    dressed(&engine.ecs, who).tank.map_or(0, |t| t.1.total())
}

#[test]
fn from_off_the_hull_they_drift_over_catch_hold_and_break_in() {
    let mut engine = station(true);
    let ship = send_over(&mut engine, Aim::Kill, 4);
    let them = crew(&engine);
    assert!(them.iter().all(|&w| is_suited(&engine.ecs, w)));
    until(&mut engine, 400, crossing);
    // It waits twelve tiles straight out of the way in, and stays there.
    let standoff = engine.defs().threats.raid.eva_standoff_tiles;
    let link = raids(&engine.ecs)[0].link;
    let there = visitors::off(engine.grids(), &link, standoff);
    let (mut held, mut met) = ([false; 4], [false; 4]);
    until(&mut engine, 900, |e| {
        assert_eq!(e.grids().get(ship).map(|g| g.transform), there);
        for (i, &who) in them.iter().enumerate() {
            held[i] |= adrift(e, who).is_some();
            assert!(adrift(e, who).is_none_or(|b| !b.rcs_armed), "no thrusters");
        }
        aboard(e)
    });
    assert_eq!(held, [true; 4], "every one of them drifted");
    assert!(engine.grids().docks.parent_link(ship).is_none());
    until(&mut engine, 300, |e| {
        for (i, &who) in them.iter().enumerate() {
            let at = e.ecs.get::<Position>(who).copied();
            met[i] |= at.is_some_and(|at| at.grid == GridId::PRIMARY && !is_outside(e.grids(), at));
        }
        met.contains(&true)
    });
    // Nobody cycled the airlock: it is gone, and the air with it.
    let level = engine.grids().primary().level(0).unwrap();
    assert_eq!(level.tile_map.tile(21, 8), Some(TileKind::Floor));
    until(&mut engine, 600, |e| {
        let atmos = &e.grids().primary().level(0).unwrap().atmos;
        atmos.mix(5, 8).pressure_pa() < 90_000
    });
}

#[test]
fn with_no_airlock_they_hold_on_outside_and_break_through_a_wall() {
    let mut engine = station(false);
    send_over(&mut engine, Aim::Kill, 3);
    let them = crew(&engine);
    let cutting = |e: &GameEngine| matches!(raids(&e.ecs)[0].stage, Stage::Breaching { .. });
    until(&mut engine, 900, cutting);
    for &who in &them {
        let at = *engine.ecs.get::<Position>(who).expect("caught hold");
        assert!(can_stay(engine.grids(), engine.defs(), at));
    }
    until(&mut engine, 700, aboard);
    let way = raids(&engine.ecs)[0].link.parent.position();
    let map = &engine.grids().primary().level(0).unwrap().tile_map;
    assert_eq!(map.tile(way.x, way.y), Some(TileKind::Floor));
    until(&mut engine, 300, |e| {
        let mut places = them.iter().filter_map(|&w| e.ecs.get::<Position>(w));
        places.any(|&at| !is_outside(e.grids(), at) && at != way)
    });
}

#[test]
fn robbers_are_fetched_with_their_loot() {
    let mut engine = station(true);
    lay(&mut engine, (10, 5), 100, 10);
    let ship = send_over(&mut engine, Aim::Rob, 2);
    until(&mut engine, 1500, aboard);
    until(&mut engine, 3000, |e| {
        e.grids().docks.parent_link(ship).is_some()
    });
    until(&mut engine, 1500, |e| raids(&e.ecs).is_empty());
    assert_eq!(count_of(&engine, 100), 0, "the alloy went with them");
    assert!(engine.grids().get(ship).is_none(), "and so did their craft");
}

#[test]
fn one_who_misses_steers_back_only_once_past() {
    let mut engine = station(true);
    send_over(&mut engine, Aim::Kill, 1);
    let who = crew(&engine)[0];
    until(&mut engine, 900, |e| adrift(e, who).is_some());
    // Knocked off course, wide of the whole hull.
    let mut body = adrift(&engine, who).unwrap();
    body.vy = -body.vx.abs();
    engine.ecs.entity_mut(who).insert(body);
    let full = gas(&engine, who);
    let way = |e: &GameEngine| {
        let raid = raids(&e.ecs)[0].clone();
        let (x, y) = way_over(&e.ecs, e.grids(), &raid, who).unwrap();
        (x as f64).hypot(y as f64)
    };
    let mut nearest = f64::MAX;
    until(&mut engine, 300, |e| {
        let body = adrift(e, who).expect("wide of it");
        if !body.rcs_armed {
            // A tick's drift more is no miss yet.
            assert!(way(e) <= nearest + 20_000.0);
            nearest = nearest.min(way(e));
        }
        body.rcs_armed
    });
    until(&mut engine, 600, |e| adrift(e, who).is_none());
    let at = *engine.ecs.get::<Position>(who).unwrap();
    assert_eq!(at.grid, GridId::PRIMARY);
    let cost = u64::from(engine.defs().spacewalk.rcs_gas_cost);
    assert!(gas(&engine, who) + 5 * cost < full, "it cost them air");
    assert!(!engine.ecs.get::<Body>(who).unwrap().dead);
}

#[test]
fn a_crossing_goes_on_the_same_after_a_load() {
    let mut engine = station(true);
    send_over(&mut engine, Aim::Kill, 4);
    let them = crew(&engine);
    until(&mut engine, 900, |e| {
        them.iter().filter(|&&w| adrift(e, w).is_some()).count() > 1
    });
    let state = engine.sim_state();
    let mut loaded = GameEngine::from_sim_state(&state).unwrap();
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    for _ in 0..400 {
        engine.tick();
        loaded.tick();
    }
    assert!(!crossing(&engine));
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
}
