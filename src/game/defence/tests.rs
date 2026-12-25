use super::*;
use crate::game::ai::raiders::{spawn_raider, RAIDER_FACTION};
use crate::game::atmosphere::Atmosphere;
use crate::game::equipment::{carried, EquipSlot, Equipment};
use crate::game::jobs::{JobAssignment, JobKind};
use crate::game::medical::{is_downed, BloodType, Body};
use crate::game::pawn_orders::{OrderQueue, PawnOrder};
use crate::game::test_support::*;
use crate::game::world::TileMap;
use crate::game::GameEngine;

const RIFLE: u16 = 106;
const RIFLE_MAGAZINE: u16 = 112;
const VEST: u16 = 8;
const HELMET: u16 = 84;

/// A 24 by 12 room of floor with good air, two bunks at its left, nobody
/// possessed, and a wall across it with a way round by the bottom.
fn room() -> GameEngine {
    let mut map = TileMap::filled(24, 12, TileKind::Floor);
    for x in 0..24 {
        map.set_tile(x, 0, TileKind::Wall).unwrap();
        map.set_tile(x, 11, TileKind::Wall).unwrap();
    }
    for y in 0..12 {
        map.set_tile(0, y, TileKind::Wall).unwrap();
        map.set_tile(23, y, TileKind::Wall).unwrap();
    }
    for (x, y) in [(2, 2), (2, 5)] {
        map.set_tile(x, y, TileKind::Bunk).unwrap();
    }
    for y in 1..9 {
        map.set_tile(14, y, TileKind::Wall).unwrap();
    }
    let mut engine = GameEngine::new(map);
    let level = engine.base_level_mut();
    level.atmos = Atmosphere::new_filled(&level.tile_map);
    engine
}

fn drop_item(engine: &mut GameEngine, kind: u16, (x, y): (u16, u16)) {
    let item = engine.defs().new_item(kind, 1);
    engine.spawn_with_id((Position::primary(x, y), item));
}

fn ticks(engine: &mut GameEngine, n: u32) {
    for _ in 0..n {
        engine.tick();
    }
}

/// Someone at `(x, y)` with this much Combat.
fn crew(engine: &mut GameEngine, (x, y): (u16, u16), combat: u8) -> Entity {
    spawn_crew_at(engine, x, y);
    let who = crew_entity_at(engine, x, y).unwrap();
    let mut skills = Skills([1; crate::game::defs::SKILL_COUNT]);
    skills.0[Skill::Combat.index()] = combat;
    let whole = Body::whole(BloodType::default());
    engine
        .ecs
        .entity_mut(who)
        .insert((whole, Equipment::default(), skills));
    who
}

/// What the armoury holds, lying on the floor by (8, 9).
fn arms(engine: &mut GameEngine) {
    for (i, kind) in [RIFLE, RIFLE_MAGAZINE, RIFLE_MAGAZINE, VEST, HELMET]
        .into_iter()
        .enumerate()
    {
        drop_item(engine, kind, (6 + i as u16, 9));
    }
}

fn wears(engine: &GameEngine, who: Entity, slot: EquipSlot) -> Option<u16> {
    let item = engine.ecs.get::<Equipment>(who)?.get(slot)?;
    engine
        .ecs
        .get::<crate::game::world::Item>(item)
        .map(|i| i.item_type_id)
}

fn at(engine: &GameEngine, who: Entity) -> Position {
    *engine.ecs.get::<Position>(who).unwrap()
}

#[test]
fn the_alarm_arms_those_who_fight_and_the_others_shelter() {
    let mut engine = room();
    let fighter = crew(&mut engine, (10, 5), 2);
    let other = crew(&mut engine, (11, 7), 1);
    arms(&mut engine);
    engine.set_alarm(true);
    ticks(&mut engine, 250);
    assert!(is_armed(&engine.ecs, fighter));
    assert_eq!(wears(&engine, fighter, EquipSlot::OuterSuit), Some(VEST));
    assert_eq!(wears(&engine, fighter, EquipSlot::Head), Some(HELMET));
    assert!(!is_armed(&engine.ecs, other));
    let bed = at(&engine, other);
    assert!(is_by_bunk(engine.grids(), bed), "{bed:?}");
}

#[test]
fn called_off_they_put_it_all_down_again() {
    let mut engine = room();
    let who = crew(&mut engine, (10, 5), 2);
    arms(&mut engine);
    engine.set_alarm(true);
    ticks(&mut engine, 250);
    assert!(is_armed(&engine.ecs, who));
    engine.set_alarm(false);
    ticks(&mut engine, 60);
    assert_eq!(carried::carried(&engine.ecs, who), []);
    assert!(engine.ecs.get::<UnderArms>(who).is_none());
}

#[test]
fn told_to_they_arm_without_an_alarm_and_stay_so() {
    let mut engine = room();
    let who = crew(&mut engine, (10, 5), 0);
    arms(&mut engine);
    assert_eq!(engine.order_arm(&[who]), 1);
    ticks(&mut engine, 250);
    assert!(is_armed(&engine.ecs, who));
    engine.set_alarm(true);
    engine.set_alarm(false);
    ticks(&mut engine, 60);
    assert!(is_armed(&engine.ecs, who));
    assert_eq!(engine.order_disarm(&[who]), 1);
    ticks(&mut engine, 60);
    assert_eq!(carried::carried(&engine.ecs, who), []);
}

#[test]
fn armed_they_go_for_a_raider_out_of_sight() {
    let mut engine = room();
    let who = crew(&mut engine, (10, 5), 4);
    arms(&mut engine);
    engine.set_alarm(true);
    ticks(&mut engine, 250);
    let raider = spawn_raider(&mut engine.ecs, Position::primary(20, 3), RAIDER_FACTION);
    // Unarmed, so the fight goes one way.
    engine.ecs.entity_mut(raider).insert(Equipment::default());
    ticks(&mut engine, 600);
    let gone = engine.ecs.get_entity(raider).is_none();
    assert!(
        gone || is_downed(&engine.ecs, raider),
        "{:?}",
        at(&engine, who)
    );
}

#[test]
fn an_attack_is_for_the_armed_and_over_once_they_are_down() {
    let mut engine = room();
    let who = crew(&mut engine, (10, 5), 4);
    let raider = spawn_raider(&mut engine.ecs, Position::primary(20, 3), RAIDER_FACTION);
    engine.ecs.entity_mut(raider).insert(Equipment::default());
    let foe = engine.ecs.get::<PersistId>(raider).unwrap().0;
    assert_eq!(engine.order_attack(&[who], foe, false), 0, "no gun");
    let here = at(&engine, who);
    crate::game::equipment::stock::hand(&mut engine.ecs, who, here, RIFLE, 1);
    crate::game::equipment::stock::give(&mut engine.ecs, who, here, RIFLE_MAGAZINE, 1);
    assert_eq!(engine.order_attack(&[who], foe, false), 1);
    ticks(&mut engine, 600);
    assert!(is_downed(&engine.ecs, raider));
    assert!(engine.ecs.get::<OrderQueue>(who).is_none(), "done");
}

#[test]
fn holding_they_stay_for_good() {
    let mut engine = room();
    let who = crew(&mut engine, (10, 5), 2);
    let to = Position::primary(12, 9);
    assert_eq!(engine.order_hold(&[who], to, false), 1);
    ticks(&mut engine, 300);
    assert_eq!(at(&engine, who), to);
    let queue = engine.ecs.get::<OrderQueue>(who).unwrap();
    assert_eq!(queue.orders.front(), Some(&PawnOrder::Hold(to)));
}

#[test]
fn the_alarm_takes_people_off_their_work_and_a_save_keeps_it() {
    let mut engine = room();
    let who = crew(&mut engine, (10, 5), 2);
    arms(&mut engine);
    engine.set_alarm(true);
    ticks(&mut engine, 20);
    let job = engine.ecs.get::<JobAssignment>(who).map(|a| a.job);
    assert!(matches!(job, Some(JobKind::Arm { .. })), "{job:?}");
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    assert!(loaded.alarm());
    ticks(&mut engine, 200);
    ticks(&mut loaded, 200);
    assert_eq!(engine.canonical_hash(), loaded.canonical_hash());
}
