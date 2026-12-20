//! Tests of the wait between an encumbered player's steps (`step_wait.rs`).
//! Steel Sheets (kind 4) weigh 1 kg each, in stacks of 20; the built-in
//! `encumbrance.ron` adds 1 tick per step from 20 kg (exclusive), 2 from
//! 30 kg and 4 from 40 kg.

use crate::game::test_support::*;
use crate::game::world::{MoveIntent, PlayerCommand, Position, StepCooldown};
use crate::game::GameEngine;

/// The test room's player, stripped, carrying `steel` Steel Sheets.
fn loaded(steel: u16) -> GameEngine {
    let mut engine = engine_with_test_room();
    let player = engine.player().unwrap();
    strip(&mut engine, player);
    give(&mut engine, player, 4, steel);
    assert_eq!(held(&engine, player, 4), steel, "all carried");
    engine
}

/// The ticks on which the player stood somewhere new, over `ticks` ticks
/// with a move right always queued (as a held key keeps one queued).
fn step_ticks(engine: &mut GameEngine, ticks: u64) -> Vec<u64> {
    let mut steps = Vec::new();
    for t in 1..=ticks {
        if engine.queued_intents() == 0 {
            engine.enqueue_move(MoveIntent::right());
        }
        let before = player_pos(engine);
        engine.tick();
        if player_pos(engine) != before {
            steps.push(t);
        }
    }
    steps
}

#[test]
fn exactly_the_soft_limit_steps_every_tick() {
    let mut engine = loaded(20);
    assert_eq!(engine.load_of(engine.player().unwrap()).mass_g, 20_000);
    assert_eq!(step_ticks(&mut engine, 3), vec![1, 2, 3]);
    assert!(engine
        .ecs
        .get::<StepCooldown>(engine.player().unwrap())
        .is_none());
}

#[test]
fn above_the_soft_limit_each_step_waits_its_tier() {
    let mut engine = loaded(21);
    assert_eq!(engine.load_of(engine.player().unwrap()).extra_step_ticks, 1);
    assert_eq!(step_ticks(&mut engine, 3), vec![1, 3]);
    let mut engine = loaded(31);
    assert_eq!(step_ticks(&mut engine, 3), vec![1]);
    assert_eq!(player_pos(&engine), Position::primary(6, 5));
}

#[test]
fn a_queued_move_waits_and_is_not_dropped() {
    let mut engine = loaded(25);
    engine.enqueue_move(MoveIntent::right());
    engine.enqueue_move(MoveIntent::right());
    engine.tick();
    assert_eq!(player_pos(&engine), Position::primary(6, 5));
    engine.tick();
    assert_eq!(player_pos(&engine), Position::primary(6, 5), "waiting");
    assert_eq!(engine.queued_intents(), 1, "the move is still queued");
    let player = engine.player().unwrap();
    assert_eq!(engine.load_of(player).step_wait, 0, "the wait is over");
    engine.tick();
    assert_eq!(player_pos(&engine), Position::primary(7, 5));
    assert_eq!(engine.queued_intents(), 0);
}

#[test]
fn a_turn_applies_during_the_wait_and_its_move_follows() {
    let mut engine = loaded(25);
    engine.enqueue_move(MoveIntent::right());
    engine.tick();
    engine.enqueue(PlayerCommand::Face { dx: 0, dy: -1 });
    engine.enqueue_move(MoveIntent::up());
    engine.tick();
    assert_eq!(engine.player_facing().unwrap().offset(), (0, -1));
    assert_eq!(player_pos(&engine), Position::primary(6, 5));
    engine.tick();
    assert_eq!(player_pos(&engine), Position::primary(6, 4));
}

#[test]
fn a_blocked_move_costs_no_wait() {
    let mut engine = loaded(25);
    let player = engine.player().unwrap();
    engine
        .ecs
        .entity_mut(player)
        .insert(Position::primary(1, 5));
    engine.enqueue_move(MoveIntent::left());
    engine.tick();
    assert_eq!(player_pos(&engine), Position::primary(1, 5));
    assert_eq!(engine.load_of(player).step_wait, 0);
    assert_eq!(step_ticks(&mut engine, 1), vec![1]);
}

#[test]
fn a_game_saved_mid_wait_goes_on_the_same_after_a_load() {
    let mut engine = loaded(31);
    engine.enqueue_move(MoveIntent::right());
    engine.tick();
    engine.enqueue_move(MoveIntent::right());
    engine.tick();
    assert_eq!(engine.load_of(engine.player().unwrap()).step_wait, 1);
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    let a = step_ticks(&mut engine, 6);
    let b = step_ticks(&mut loaded, 6);
    assert_eq!(a, vec![2, 5]);
    assert_eq!(a, b);
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
}

#[test]
fn climbing_through_a_broken_window_takes_longer_than_floor() {
    use crate::game::world::TileKind;
    let mut engine = crate::game::test_support::engine_with_test_room();
    engine
        .tile_map_mut()
        .set_tile(6, 5, TileKind::BrokenWindow)
        .unwrap();
    for _ in 0..2 {
        engine.enqueue_move(MoveIntent::right());
    }
    engine.tick();
    assert_eq!(engine.player_position(), Some(Position::primary(6, 5)));
    let mut ticks = 0;
    while engine.player_position() == Some(Position::primary(6, 5)) {
        engine.tick();
        ticks += 1;
        assert!(ticks < 100, "it ends");
    }
    let kind = engine.defs().tile(TileKind::BrokenWindow);
    assert_eq!(ticks, kind.cross_ticks + 1);
}
