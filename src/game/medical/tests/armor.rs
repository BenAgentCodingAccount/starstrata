//! Attacks on a body, through worn armour.

use super::super::armor::{hit_body, past_armor};
use super::*;
use crate::game::attack::Attack;

const ARMOUR_VEST: u16 = 8;
const HARD_HAT: u16 = 13;
const SECURITY_HELMET: u16 = 84;

const ROUND: Attack = Attack::new(20, DamageKind::Brute);

fn through(engine: &GameEngine, part: BodyPart, attack: Attack) -> u32 {
    past_armor(&engine.ecs, engine.player().unwrap(), part, &attack).through
}

#[test]
fn a_vest_takes_its_share_of_a_round_to_the_chest_only() {
    let mut engine = engine_with_test_room();
    assert_eq!(through(&engine, BodyPart::Chest, ROUND), 2000);
    wear(&mut engine, EquipSlot::OuterSuit, ARMOUR_VEST);
    assert_eq!(through(&engine, BodyPart::Chest, ROUND), 1000);
    assert_eq!(through(&engine, BodyPart::Head, ROUND), 2000);
    assert_eq!(through(&engine, BodyPart::LeftLeg, ROUND), 2000);
    // Within its threshold it stops everything; just past it, its share.
    let weak = |n| Attack::new(n, DamageKind::Brute);
    assert_eq!(through(&engine, BodyPart::Chest, weak(8)), 0);
    assert_eq!(through(&engine, BodyPart::Chest, weak(9)), 450);
    // It does nothing against a kind it does not name.
    let shock = Attack::new(5, DamageKind::Stamina);
    assert_eq!(through(&engine, BodyPart::Chest, shock), 500);
}

#[test]
fn a_helmet_guards_the_head_better_than_a_hard_hat() {
    let mut engine = engine_with_test_room();
    wear(&mut engine, EquipSlot::Head, HARD_HAT);
    assert_eq!(through(&engine, BodyPart::Head, ROUND), 1700);
    wear(&mut engine, EquipSlot::Head, SECURITY_HELMET);
    assert_eq!(through(&engine, BodyPart::Head, ROUND), 1000);
}

#[test]
fn armour_in_a_hand_protects_nothing() {
    let mut engine = engine_with_test_room();
    wear(&mut engine, EquipSlot::LeftHand, ARMOUR_VEST);
    assert_eq!(through(&engine, BodyPart::Chest, ROUND), 2000);
}

#[test]
fn what_gets_through_hurts_the_part_it_hit() {
    let mut engine = engine_with_test_room();
    wear(&mut engine, EquipSlot::OuterSuit, ARMOUR_VEST);
    let player = engine.player().unwrap();
    engine.ecs.entity_mut(player).insert(Body::default());
    // Demolition counts only against structures.
    let breach = Attack {
        demolition_pct: 1000,
        ..ROUND
    };
    let dealt = hit_body(&mut engine.ecs, player, BodyPart::Chest, &breach);
    assert_eq!((dealt.through, dealt.stopped), (1000, 1000));
    assert_eq!(dealt.worn, [ARMOUR_VEST]);
    let body = player_body(&engine);
    assert_eq!(body.part(BodyPart::Chest).brute, 1000);
    assert_eq!(body.damage(), 1000);
    let nobody = crate::game::spawn_with_id(&mut engine.ecs, Position::primary(1, 1));
    assert_eq!(
        hit_body(&mut engine.ecs, nobody, BodyPart::Chest, &ROUND).through,
        0
    );
}
