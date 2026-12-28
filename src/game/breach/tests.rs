use super::*;
use crate::game::allegiance::Allegiance;
use crate::game::atmosphere::{Gas, ROOM_TEMPERATURE};
use crate::game::equipment::stock;
use crate::game::grid::GridOwner;
use crate::game::medical::{Body, BodyPart};
use crate::game::pawn_orders::{can_do, OrderQueue, PawnOrder};
use crate::game::raid::tests::station;
use crate::game::test_support::{crew_entity_at, spawn_crew_at};
use crate::game::world::{PlayerCommand, TileKind, TileState};
use crate::game::GameEngine;

const CHARGE: u16 = 167;
const CUTTER: u16 = 111;
const CELL: u16 = 89;

/// The station with a wall down its middle, at x 12.
fn split() -> GameEngine {
    let mut engine = station(true);
    for y in 3..13 {
        let map = engine.tile_map_mut();
        map.set_tile(12, y, TileKind::Wall).unwrap();
    }
    let level = engine.base_level_mut();
    level.atmos = crate::game::atmosphere::Atmosphere::new_filled(&level.tile_map);
    engine
}

/// Somebody of the crew at `at` with `count` of each of `kinds` on them.
fn with(engine: &mut GameEngine, (x, y): (u16, u16), kinds: &[(u16, u16)]) -> Entity {
    spawn_crew_at(engine, x, y);
    let who = crew_entity_at(engine, x, y).unwrap();
    let parts = (
        Body::default(),
        crate::game::equipment::Equipment::default(),
    );
    engine.ecs.entity_mut(who).insert(parts);
    for &(kind, count) in kinds {
        stock::give(&mut engine.ecs, who, Position::primary(x, y), kind, count);
    }
    who
}

fn tile(engine: &GameEngine, (x, y): (u16, u16)) -> Option<TileKind> {
    let level = engine.grids().primary().level(0).unwrap();
    level.tile_map.tile(x, y)
}

fn mix(engine: &GameEngine, (x, y): (u16, u16)) -> crate::game::atmosphere::GasMix {
    engine.grids().primary().level(0).unwrap().atmos.mix(x, y)
}

fn hurt(engine: &GameEngine, who: Entity) -> u32 {
    let body = engine.ecs.get::<Body>(who).unwrap();
    BodyPart::ALL.iter().map(|&p| body.part(p).total()).sum()
}

fn ticks(engine: &mut GameEngine, n: u32) {
    for _ in 0..n {
        engine.tick();
    }
}

#[test]
fn a_charge_takes_out_its_one_tile_and_blows_hot_gas_in_behind_it() {
    let mut engine = split();
    let who = with(&mut engine, (11, 8), &[(CHARGE, 1)]);
    let behind = with(&mut engine, (13, 8), &[]);
    let at = Position::primary(12, 8);
    engine.enqueue_for(who, PlayerCommand::PlantCharge { at });
    ticks(&mut engine, 50);
    assert_eq!(tile(&engine, (12, 8)), Some(TileKind::Wall), "it beeps yet");
    assert!(charge::on(&engine.ecs, at).is_some());
    let before = hurt(&engine, who);
    engine.tick();
    assert!(charge::on(&engine.ecs, at).is_none());
    assert_eq!(tile(&engine, (12, 8)), Some(TileKind::Floor));
    for y in [7, 9] {
        assert_eq!(tile(&engine, (12, y)), Some(TileKind::Wall), "{y}");
    }
    let blown = mix(&engine, (13, 8));
    assert!(blown.temperature > ROOM_TEMPERATURE + 10_000, "{blown:?}");
    assert!(blown.amount(Gas::CO2) > 300_000, "{blown:?}");
    assert_eq!(hurt(&engine, who), before, "it blows away from them");
    assert!(hurt(&engine, behind) > 1000);
}

#[test]
fn a_hole_in_the_hull_lets_the_air_out() {
    let mut engine = station(true);
    let who = with(&mut engine, (20, 5), &[(CHARGE, 1)]);
    let full = mix(&engine, (10, 8)).pressure_pa();
    let at = Position::primary(21, 5);
    engine.enqueue_for(who, PlayerCommand::PlantCharge { at });
    ticks(&mut engine, 52);
    assert_eq!(tile(&engine, (21, 5)), Some(TileKind::Floor));
    ticks(&mut engine, 1000);
    let left = mix(&engine, (10, 8)).pressure_pa();
    assert!(left < full / 2, "{left} of {full}");
}

#[test]
fn a_charge_sticks_only_to_what_is_shut_and_beside_them_one_to_a_tile() {
    let mut engine = split();
    let who = with(&mut engine, (11, 8), &[(CHARGE, 3)]);
    let left = |e: &GameEngine| crate::game::test_support::held(e, who, CHARGE);
    for (x, y) in [(10, 8), (12, 7), (12, 9), (13, 8)] {
        let at = Position::primary(x, y);
        engine.enqueue_for(who, PlayerCommand::PlantCharge { at });
        engine.tick();
        assert_eq!(left(&engine), 3, "{x} {y}");
    }
    let at = Position::primary(12, 8);
    for _ in 0..2 {
        engine.enqueue_for(who, PlayerCommand::PlantCharge { at });
        engine.tick();
        assert_eq!(left(&engine), 2);
    }
}

#[test]
fn told_to_somebody_with_a_cutter_goes_there_and_cuts_through() {
    // What it is, and the ticks it may take once they are at it.
    for (kind, most) in [(TileKind::Wall, 260), (TileKind::Airlock, 200)] {
        let mut engine = split();
        engine.tile_map_mut().set_tile(12, 8, kind).unwrap();
        let who = with(&mut engine, (9, 8), &[(CUTTER, 1), (CELL, 1)]);
        let at = Position::primary(12, 8);
        let order = PawnOrder::Breach { at };
        assert!(can_do(&engine.ecs, who, order));
        engine.ecs.entity_mut(who).insert(OrderQueue::of(order));
        let mut took = 0;
        while tile(&engine, (12, 8)) == Some(kind) {
            engine.tick();
            took += 1;
            assert!(took < most + 60, "{kind:?}");
        }
        assert!(took > 100, "{kind:?}: {took}");
        assert_eq!(tile(&engine, (12, 8)), Some(TileKind::Floor));
        ticks(&mut engine, 2);
        assert!(!can_do(&engine.ecs, who, order), "it is open");
    }
}

#[test]
fn told_to_somebody_with_a_charge_sets_it_and_waits() {
    let mut engine = split();
    let who = with(&mut engine, (9, 8), &[(CHARGE, 2)]);
    let at = Position::primary(12, 8);
    let order = OrderQueue::of(PawnOrder::Breach { at });
    engine.ecs.entity_mut(who).insert(order);
    ticks(&mut engine, 90);
    assert_eq!(tile(&engine, (12, 8)), Some(TileKind::Floor));
    assert_eq!(crate::game::test_support::held(&engine, who, CHARGE), 1);
    assert!(engine.ecs.get::<OrderQueue>(who).is_none());
}

#[test]
fn a_click_with_a_charge_sticks_it_on_and_with_a_wrench_hits_only_enemies() {
    let mut engine = split();
    let who = with(&mut engine, (11, 8), &[(CHARGE, 1)]);
    engine.set_player(who);
    engine.tick();
    let wall = Position::primary(12, 8);
    let plant = PlayerCommand::PlantCharge { at: wall };
    assert_eq!(engine.break_or_hit(wall), Some(plant));
    assert!(engine.jobs_by_hand(wall).iter().any(|j| j.1 == plant));
    assert_eq!(engine.break_or_hit(Position::primary(12, 5)), None);

    let mut engine = split();
    let who = with(&mut engine, (11, 8), &[(1, 1)]);
    let other = with(&mut engine, (10, 8), &[]);
    engine.set_player(who);
    let id = engine.ecs.get::<crate::game::world::PersistId>(other);
    let hit = PlayerCommand::Strike { who: id.unwrap().0 };
    let there = Position::primary(10, 8);
    assert_eq!(engine.break_or_hit(there), None, "one of ours");
    assert!(engine.jobs_by_hand(there).iter().any(|j| j.1 == hit));
    let side = Allegiance(GridOwner::Faction(1));
    engine.ecs.entity_mut(other).insert(side);
    assert_eq!(engine.break_or_hit(there), Some(hit));
}

#[test]
fn without_a_tool_nobody_can() {
    let mut engine = split();
    let who = with(&mut engine, (9, 8), &[(1, 1)]);
    let at = Position::primary(12, 8);
    assert!(!can_do(&engine.ecs, who, PawnOrder::Breach { at }));
}

#[test]
fn an_enemy_breaks_through_a_sealed_airlock_that_crew_just_open() {
    for enemy in [false, true] {
        let mut engine = split();
        let door = TileKind::Airlock;
        engine.tile_map_mut().set_tile(12, 8, door).unwrap();
        // Out of anyone's sight behind the wall.
        let other = crew_entity_at(&mut engine, 5, 8).unwrap();
        engine.ecs.despawn(other);
        let who = with(&mut engine, (11, 8), &[(CHARGE, 1)]);
        if enemy {
            let side = Allegiance(GridOwner::Faction(1));
            engine.ecs.entity_mut(who).insert(side);
        }
        let to = Position::primary(14, 8);
        let order = OrderQueue::of(PawnOrder::Move(to));
        engine.ecs.entity_mut(who).insert(order);
        let mut opened = false;
        for _ in 0..200 {
            engine.tick();
            let level = engine.grids().primary().level(0).unwrap();
            let state = level.tile_map.state(12, 8);
            opened |= state == Some(TileState::Airlock { sealed: false });
        }
        assert_eq!(opened, !enemy);
        let got = engine.ecs.get::<Position>(who).unwrap();
        assert!(got.x >= to.x, "{enemy} {got:?}");
        let left = if enemy { TileKind::Floor } else { door };
        assert_eq!(tile(&engine, (12, 8)), Some(left));
    }
}

#[test]
fn a_fuse_burns_on_the_same_after_a_load() {
    let mut engine = split();
    let who = with(&mut engine, (11, 8), &[(CHARGE, 1)]);
    let at = Position::primary(12, 8);
    engine.enqueue_for(who, PlayerCommand::PlantCharge { at });
    ticks(&mut engine, 20);
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    ticks(&mut engine, 60);
    ticks(&mut loaded, 60);
    assert_eq!(tile(&loaded, (12, 8)), Some(TileKind::Floor));
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
}
