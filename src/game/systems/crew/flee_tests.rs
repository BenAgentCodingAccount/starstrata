//! Tests of crew keeping out of air that hurts ([`super::flee`]).

use bevy_ecs::entity::Entity;

use super::flee::FLEE_RETRY_TICKS;
use crate::game::atmosphere::{Gas, GasMix};
use crate::game::blueprint::place_blueprint;
use crate::game::construction::{SiteAction, Structure};
use crate::game::equipment::{Contents, EquipSlot, Equipment};
use crate::game::jobs::JobAssignment;
use crate::game::medical::{BloodType, Body};
use crate::game::reservations::ReservedFor;
use crate::game::test_support::*;
use crate::game::world::{Path, Position, Routine, TileKind};
use crate::game::GameEngine;

const STEEL: u16 = 4;
const GAS_MASK: u16 = 12;
const OXYGEN_TANK: u16 = 22;

/// The test room (floor x and y 1..=8) with good air and nobody
/// possessed.
fn room() -> GameEngine {
    let mut engine = engine_with_test_room();
    engine.release_player();
    let level = engine.base_level_mut();
    level.atmos = crate::game::atmosphere::Atmosphere::new_filled(&level.tile_map);
    engine
}

/// A crew member with a body and room to carry, at `(x, y)`.
fn person(engine: &mut GameEngine, x: u16, y: u16) -> Entity {
    spawn_crew_at(engine, x, y);
    let who = crew_entity_at(engine, x, y).unwrap();
    engine
        .ecs
        .entity_mut(who)
        .insert((Equipment::default(), Body::whole(BloodType::default())));
    who
}

/// Nitrogen alone, at standard pressure: nothing to breathe.
fn no_oxygen() -> GasMix {
    let mut mix = GasMix::standard();
    mix.amounts[Gas::N2.index()] += mix.amounts[Gas::O2.index()];
    mix.amounts[Gas::O2.index()] = 0;
    mix
}

/// Make the floor in columns `xs` air with no oxygen.
fn bad_air(engine: &mut GameEngine, xs: std::ops::RangeInclusive<u16>) {
    let atmos = &mut engine.base_level_mut().atmos;
    for x in xs {
        for y in 1..=8 {
            atmos.set_mix(x, y, no_oxygen()).unwrap();
        }
    }
}

fn at(engine: &GameEngine, who: Entity) -> Position {
    *engine.ecs.get::<Position>(who).unwrap()
}

fn ticks(engine: &mut GameEngine, n: u32) {
    for _ in 0..n {
        engine.tick();
    }
}

fn wear(engine: &mut GameEngine, who: Entity, slot: EquipSlot, kind: u16) {
    let item = engine.defs().new_item(kind, 1);
    let item = engine.spawn_with_id(item);
    let mut equipment = engine.ecs.get::<Equipment>(who).cloned().unwrap();
    equipment.set(slot, Some(item));
    engine.ecs.entity_mut(who).insert(equipment);
}

/// A storage unit at `(x, y)` holding steel, and a wall blueprint at
/// `bp` that needs it.
fn haul(engine: &mut GameEngine, (x, y): (u16, u16), bp: (u16, u16)) {
    engine
        .base_level_mut()
        .tile_map
        .set_tile(x, y, TileKind::Storage)
        .unwrap();
    crate::game::storage::spawn_units(&mut engine.ecs);
    let unit = crate::game::storage::unit_at(&engine.ecs, Position::primary(x, y)).unwrap();
    let item = engine.defs().new_item(STEEL, 5);
    let item = engine.spawn_with_id(item);
    engine.ecs.entity_mut(unit).insert(Contents(vec![item]));
    let grids = std::mem::take(engine.grids_mut());
    let at = Position::primary(bp.0, bp.1);
    let action = SiteAction::Build(Structure::Wall);
    place_blueprint(&mut engine.ecs, &grids, at, action, true).unwrap();
    *engine.grids_mut() = grids;
}

fn haulers(engine: &mut GameEngine) -> Vec<Option<u64>> {
    let mut q = engine.ecs.query::<&ReservedFor>();
    q.iter(&engine.ecs).map(|c| c.hauler).collect()
}

#[test]
fn unsuited_crew_drop_their_job_and_get_out_of_bad_air() {
    let mut engine = room();
    let who = person(&mut engine, 2, 2);
    haul(&mut engine, (7, 2), (2, 6));
    let carrying = |e: &GameEngine| {
        e.ecs
            .get::<JobAssignment>(who)
            .is_some_and(|j| j.stage == crate::game::jobs::JobStage::Deliver)
    };
    for _ in 0..400 {
        if carrying(&engine) {
            break;
        }
        engine.tick();
    }
    assert!(carrying(&engine), "picked the steel up");
    assert!(at(&engine, who).x >= 5, "{:?}", at(&engine, who));
    assert!(haulers(&mut engine).iter().any(Option::is_some));
    bad_air(&mut engine, 5..=8);
    engine.tick();
    assert!(engine.ecs.get::<JobAssignment>(who).is_none(), "dropped it");
    assert!(
        haulers(&mut engine).iter().all(Option::is_none),
        "nobody brings the stack"
    );
    ticks(&mut engine, 30);
    // The bad air spreads a tile or so, and they keep ahead of it.
    let x = at(&engine, who).x;
    assert!((3..=4).contains(&x), "the nearest good air: {x}");
    // In good air they go on, keeping out of the bad.
    for _ in 0..300 {
        engine.tick();
        assert!(at(&engine, who).x <= 4, "{:?}", at(&engine, who));
    }
}

#[test]
fn nobody_unsuited_takes_a_job_in_bad_air() {
    let mut engine = room();
    let who = person(&mut engine, 6, 2);
    haul(&mut engine, (2, 2), (6, 6));
    bad_air(&mut engine, 1..=3);
    ticks(&mut engine, 30);
    assert!(engine.ecs.get::<JobAssignment>(who).is_none());
    // With a mask and a tank they can, and do.
    wear(&mut engine, who, EquipSlot::Mask, GAS_MASK);
    wear(&mut engine, who, EquipSlot::Back, OXYGEN_TANK);
    engine.tick();
    assert!(engine.ecs.get::<JobAssignment>(who).is_some());
}

#[test]
fn crew_with_a_mask_and_a_tank_breathe_from_it_and_stay() {
    let mut engine = room();
    let who = person(&mut engine, 2, 2);
    wear(&mut engine, who, EquipSlot::Mask, GAS_MASK);
    wear(&mut engine, who, EquipSlot::Back, OXYGEN_TANK);
    bad_air(&mut engine, 1..=3);
    engine.tick();
    assert!(engine.ecs.get::<Body>(who).unwrap().internals, "turned on");
    ticks(&mut engine, 40);
    assert_eq!(at(&engine, who), Position::primary(2, 2), "stayed");
    let body = engine.ecs.get::<Body>(who).unwrap();
    assert_eq!(body.oxy, 0, "breathing well");
    // In good air again, they save the tank.
    engine.ecs.entity_mut(who).insert(Position::primary(6, 2));
    engine.tick();
    assert!(
        !engine.ecs.get::<Body>(who).unwrap().internals,
        "turned off"
    );
}

#[test]
fn the_possessed_are_never_moved_out_of_bad_air() {
    let mut engine = room();
    let who = person(&mut engine, 2, 2);
    engine.set_player(who);
    bad_air(&mut engine, 1..=3);
    ticks(&mut engine, 30);
    assert_eq!(at(&engine, who), Position::primary(2, 2));
}

#[test]
fn with_no_good_air_in_reach_they_wait_before_searching_again() {
    let mut engine = room();
    let who = person(&mut engine, 4, 4);
    engine.ecs.entity_mut(who).insert(Routine {
        def_index: 0,
        phase: crate::game::routine::Phase::Home,
        phase_ticks_left: 100_000,
        idle_ticks_left: 0,
        replan_ticks_left: 0,
    });
    bad_air(&mut engine, 1..=8);
    engine.tick();
    let wait = |e: &GameEngine| e.ecs.get::<Routine>(who).unwrap().replan_ticks_left;
    assert_eq!(wait(&engine), FLEE_RETRY_TICKS, "searched once, found none");
    ticks(&mut engine, 5);
    assert_eq!(wait(&engine), FLEE_RETRY_TICKS - 5, "and waits");
    assert!(engine.ecs.get::<Path>(who).unwrap().0.is_empty());
}
