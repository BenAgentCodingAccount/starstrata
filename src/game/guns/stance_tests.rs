//! Holding a gun: wielding, the waits, and how spread grows and fades.

use super::stance::{spread, toggle_wield, wield_step_ticks};
use super::tests::{hold, id, room, run};
use super::Stance;
use crate::game::defs::{Defs, HandlingDef, MAX_SPREAD};
use crate::game::engine::GameEngine;
use crate::game::equipment::{EquipSlot, Refusal};
use crate::game::world::{MoveIntent, PlayerCommand};

const PISTOL: u16 = 85;

fn pistol() -> HandlingDef {
    Defs::builtin().handling(PISTOL).unwrap()
}

fn stance(engine: &GameEngine) -> Option<Stance> {
    engine.ecs.get::<Stance>(engine.player().unwrap()).copied()
}

fn spread_now(engine: &GameEngine) -> u32 {
    spread(&engine.ecs, engine.player().unwrap()).unwrap()
}

/// A room with a pistol in the player's active hand, ready to shoot.
fn armed() -> GameEngine {
    let (mut engine, _) = room();
    hold(&mut engine, EquipSlot::LeftHand, PISTOL, 1);
    for _ in 0..=pistol().ready_ticks {
        engine.tick();
    }
    engine
}

#[test]
fn a_gun_in_hand_is_ready_after_its_ready_time() {
    let (mut engine, _) = room();
    let gun = hold(&mut engine, EquipSlot::LeftHand, PISTOL, 1);
    engine.tick();
    let s = stance(&engine).unwrap();
    assert_eq!((s.gun, s.wielded), (id(&engine, gun), false));
    assert_eq!(s.wait, pistol().ready_ticks);
    for _ in 0..pistol().ready_ticks {
        engine.tick();
    }
    assert_eq!(stance(&engine).unwrap().wait, 0);
    assert_eq!(spread_now(&engine), pistol().one.spread);
}

#[test]
fn swapping_hands_starts_over() {
    let mut engine = armed();
    run(&mut engine, PlayerCommand::Wield);
    run(&mut engine, PlayerCommand::SwapHands);
    assert_eq!(stance(&engine), None, "no gun in the active hand");
    run(&mut engine, PlayerCommand::SwapHands);
    let s = stance(&engine).unwrap();
    assert_eq!((s.wielded, s.wait), (false, pistol().ready_ticks));
}

#[test]
fn wielding_takes_time_and_steadies_and_using_it_again_lowers_it() {
    let mut engine = armed();
    run(&mut engine, PlayerCommand::Wield);
    let s = stance(&engine).unwrap();
    assert_eq!((s.wielded, s.wait), (true, pistol().wield_ticks));
    assert_eq!(spread_now(&engine), pistol().two.spread);
    run(&mut engine, PlayerCommand::Wield);
    assert!(!stance(&engine).unwrap().wielded);
    assert_eq!(spread_now(&engine), pistol().one.spread);
}

#[test]
fn a_full_other_hand_refuses_and_filling_it_lowers_the_gun() {
    let mut engine = armed();
    let player = engine.player().unwrap();
    run(&mut engine, PlayerCommand::Wield);
    hold(&mut engine, EquipSlot::RightHand, 1, 1);
    engine.tick();
    assert!(!stance(&engine).unwrap().wielded);
    let refused = toggle_wield(&mut engine.ecs, player);
    assert_eq!(refused, Err(Refusal::SlotTaken));
}

#[test]
fn a_step_sways_the_aim_and_it_settles() {
    let mut engine = armed();
    let one = pistol().one;
    run(&mut engine, PlayerCommand::Move(MoveIntent::right()));
    assert_eq!(spread_now(&engine), one.spread + one.moving);
    run(&mut engine, PlayerCommand::Move(MoveIntent::left()));
    let twice = spread_now(&engine);
    assert_eq!(twice, one.spread + one.moving, "steps don't add up");
    for _ in 0..one.moving.div_ceil(one.recovery) {
        engine.tick();
    }
    assert_eq!(spread_now(&engine), one.spread);
}

#[test]
fn spread_has_a_most() {
    let mut engine = armed();
    let player = engine.player().unwrap();
    engine.ecs.get_mut::<Stance>(player).unwrap().kick = u32::MAX;
    assert_eq!(spread_now(&engine), MAX_SPREAD);
}

#[test]
fn only_a_wielded_gun_slows_a_step() {
    let mut engine = armed();
    let player = engine.player().unwrap();
    let mut defs = engine.ecs.resource_mut::<Defs>();
    for row in &mut defs.handling.classes {
        row.handling.wield_step_ticks = 2;
    }
    assert_eq!(wield_step_ticks(&engine.ecs, player), 0);
    run(&mut engine, PlayerCommand::Wield);
    assert_eq!(wield_step_ticks(&engine.ecs, player), 2);
}
