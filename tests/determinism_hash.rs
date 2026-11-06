//! Integration tests for `GameEngine::canonical_hash()` (P0-2).
//!
//! Verifies that the canonical determinism hash is stable across identical
//! simulations and sensitive to tick count, tile map, and input buffer
//! differences. Exercises only the public simulation API — no renderer,
//! window, or GPU types.

use starstrata::game::{GameEngine, MoveIntent, TileKind};

/// Woven intent sequence: 2 right, 1 up, 1 down, cycling.
fn weave_intent(i: u64) -> MoveIntent {
    match i % 4 {
        0 => MoveIntent::right(),
        1 => MoveIntent::right(),
        2 => MoveIntent::up(),
        _ => MoveIntent::down(),
    }
}

#[test]
fn determinism_hash_1000_ticks() {
    // Two engines, identical woven input, 1000 ticks each -> equal hashes.
    let mut a = GameEngine::new_with_test_room();
    let mut b = GameEngine::new_with_test_room();
    for i in 0..1000 {
        let intent = weave_intent(i);
        a.enqueue_move(intent);
        b.enqueue_move(intent);
    }
    for _ in 0..1000 {
        a.tick();
        b.tick();
    }
    assert_eq!(a.canonical_hash(), b.canonical_hash());
}

#[test]
fn determinism_hash_differs_with_different_inputs() {
    // Different input sequences over 1000 tiles -> different hashes.
    // Engine a weaves right/right/up/down; engine b weaves left/left/up/down.
    let mut a = GameEngine::new_with_test_room();
    let mut b = GameEngine::new_with_test_room();
    for i in 0..1000 {
        let intent_a = weave_intent(i);
        let intent_b = match i % 4 {
            0 => MoveIntent::left(),
            1 => MoveIntent::left(),
            2 => MoveIntent::up(),
            _ => MoveIntent::down(),
        };
        a.enqueue_move(intent_a);
        b.enqueue_move(intent_b);
    }
    for _ in 0..1000 {
        a.tick();
        b.tick();
    }
    assert_ne!(a.canonical_hash(), b.canonical_hash());
}

#[test]
fn determinism_hash_self_deterministic() {
    // One engine, two calls with no mutation -> equal hashes.
    let engine = GameEngine::new_with_test_room();
    let h1 = engine.canonical_hash();
    let h2 = engine.canonical_hash();
    assert_eq!(h1, h2);
}

#[test]
fn determinism_hash_empty_input_buffer() {
    // Two engines, no intents, 1000 ticks each -> equal hashes.
    let mut a = GameEngine::new_with_test_room();
    let mut b = GameEngine::new_with_test_room();
    for _ in 0..1000 {
        a.tick();
        b.tick();
    }
    assert_eq!(a.canonical_hash(), b.canonical_hash());
}

#[test]
fn determinism_hash_tick_count_sensitivity() {
    // Fresh engine (tick 0) vs engine after 1 tick -> different hashes.
    let a = GameEngine::new_with_test_room();
    let mut b = GameEngine::new_with_test_room();
    b.tick();
    assert_ne!(a.canonical_hash(), b.canonical_hash());
}

#[test]
fn determinism_hash_tile_map_sensitivity() {
    // Same intents/ticks; flip one tile in b -> different hashes.
    let mut a = GameEngine::new_with_test_room();
    let mut b = GameEngine::new_with_test_room();
    for _ in 0..100 {
        a.tick();
        b.tick();
    }
    b.tile_map
        .set_tile(2, 2, TileKind::Wall)
        .expect("flip interior tile in bounds");
    assert_ne!(a.canonical_hash(), b.canonical_hash());
}

#[test]
fn determinism_hash_input_buffer_sensitivity() {
    // Same state; queue one extra intent in b only -> different hashes.
    let mut a = GameEngine::new_with_test_room();
    let mut b = GameEngine::new_with_test_room();
    for _ in 0..100 {
        a.tick();
        b.tick();
    }
    b.enqueue_move(MoveIntent::right());
    assert_ne!(a.canonical_hash(), b.canonical_hash());
}
