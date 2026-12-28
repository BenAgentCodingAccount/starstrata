use super::*;
use crate::game::ai::raiders::{spawn_raider, RAIDER_FACTION};
use crate::game::equipment::{stock, EquipSlot};
use crate::game::raid::tests::station;
use crate::game::test_support::{crew_entity_at, spawn_crew_at};
use crate::game::GameEngine;

const WRENCH: u16 = 1;
const SCALPEL: u16 = 70;
const CROWBAR: u16 = 82;
const CUTTER: u16 = 111;

/// Somebody at (8, 8) with `kind` in hand, and somebody else at (9, 8).
fn two(kind: u16) -> (GameEngine, Entity, Entity) {
    let mut engine = station(false);
    let mut put = |x| {
        spawn_crew_at(&mut engine, x, 8);
        let who = crew_entity_at(&mut engine, x, 8).unwrap();
        let parts = (Body::default(), Equipment::default());
        engine.ecs.entity_mut(who).insert(parts);
        who
    };
    let (who, other) = (put(8), put(9));
    stock::give(&mut engine.ecs, who, Position::primary(8, 8), kind, 1);
    engine.tick();
    (engine, who, other)
}

fn hurt(engine: &GameEngine, who: Entity) -> (u32, u32) {
    let body = engine.ecs.get::<Body>(who).unwrap();
    let parts = BodyPart::ALL.map(|p| body.part(p));
    let sum = |of: fn(&crate::game::medical::PartDamage) -> u32| parts.iter().map(of).sum();
    (sum(|p| p.brute), sum(|p| p.burn))
}

fn id(engine: &GameEngine, who: Entity) -> u64 {
    engine.ecs.get::<PersistId>(who).unwrap().0
}

#[test]
fn a_blow_lands_and_the_next_has_to_wait() {
    let (mut engine, who, other) = two(WRENCH);
    let hit = PlayerCommand::Strike {
        who: id(&engine, other),
    };
    let mut before = hurt(&engine, other).0;
    for landed in [true, false] {
        engine.enqueue_for(who, hit);
        engine.tick();
        let now = hurt(&engine, other).0;
        assert_eq!(now > before, landed);
        before = now;
    }
    for _ in 0..12 {
        engine.tick();
    }
    let before = hurt(&engine, other).0;
    engine.enqueue_for(who, hit);
    engine.tick();
    assert!(hurt(&engine, other).0 >= before + 900);
}

#[test]
fn nobody_is_hit_from_afar_or_with_a_bare_hand() {
    for (kind, x) in [(WRENCH, 11), (4, 9)] {
        let (mut engine, who, other) = two(kind);
        let there = Position::primary(x, 8);
        engine.ecs.entity_mut(other).insert(there);
        let hit = PlayerCommand::Strike {
            who: id(&engine, other),
        };
        engine.enqueue_for(who, hit);
        engine.tick();
        assert_eq!(hurt(&engine, other).0, 0);
    }
}

#[test]
fn a_plasma_cutter_hits_hardest_and_burns() {
    let defs = Defs::builtin();
    let of = |kind| defs.item(kind).unwrap().melee.unwrap().damage;
    let others = defs.items.iter().filter(|i| i.id != CUTTER);
    let next = others.filter_map(|i| i.melee).map(|m| m.damage).max();
    assert!(of(CUTTER) >= 2 * next.unwrap());
    assert!(of(CROWBAR) > of(SCALPEL));

    let (mut engine, who, other) = two(CUTTER);
    for _ in 0..30 {
        engine.tick();
    }
    let before = hurt(&engine, other);
    let middle = |v: i64| v * TILE + TILE / 2;
    let burn = PlayerCommand::Fire {
        x: middle(9),
        y: middle(8),
    };
    engine.enqueue_for(who, burn);
    engine.tick();
    let after = hurt(&engine, other);
    assert!(after.1 >= before.1 + 2900, "{before:?} {after:?}");
}

#[test]
fn a_raider_out_of_rounds_beats_whoever_is_beside_them() {
    let mut engine = station(false);
    let crew = crew_entity_at(&mut engine, 5, 8).unwrap();
    engine.ecs.entity_mut(crew).insert(Body::default());
    let at = Position::primary(6, 8);
    let raider = spawn_raider(&mut engine.ecs, at, RAIDER_FACTION);
    for it in carried::carried(&engine.ecs, raider) {
        engine.ecs.despawn(it.item);
    }
    engine.ecs.entity_mut(raider).insert(Equipment::default());
    stock::give(&mut engine.ecs, raider, at, CROWBAR, 1);
    for _ in 0..40 {
        engine.tick();
    }
    let held = engine.ecs.get::<Equipment>(raider).unwrap();
    assert!(held.get(EquipSlot::LeftHand).is_some() || held.get(EquipSlot::RightHand).is_some());
    assert!(hurt(&engine, crew).0 > 1000);
}

#[test]
fn a_wait_goes_on_the_same_after_a_load() {
    let (mut engine, who, other) = two(WRENCH);
    let hit = PlayerCommand::Strike {
        who: id(&engine, other),
    };
    engine.enqueue_for(who, hit);
    engine.tick();
    assert!(engine.ecs.get::<Swing>(who).is_some());
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    for _ in 0..20 {
        engine.tick();
        loaded.tick();
    }
    assert!(engine.ecs.get::<Swing>(who).is_none());
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
}
