//! Integration tests for the demo scene that require rendering crate imports.
//!
//! These tests are kept separate from `src/game/engine/` to avoid importing
//! `crate::render` in the pure simulation `game/` module (AGENTS.md Rule #1).

use starstrata::game::demo_scene::LYING;
use starstrata::game::engine::GameEngine;
use starstrata::game::world::{Heading, PlayerCommand, Position, TileState};
use starstrata::game::{ComponentRecord, EntityRecord};
use starstrata::render::input::{held_move_to_enqueue, StarstrataInput};
use starstrata::render::{build_snapshot, snapshot::snapshot_to_grid};

#[test]
fn held_movement_key_enqueues_at_most_one_per_tick() {
    // Test that held movement key only enqueues when queue is empty,
    // simulating the graphics main loop calling the helper each iteration.
    let mut engine = GameEngine::new_with_test_room();
    // Player starts at (5, 5) in a 10x10 room with walls at borders

    // Simulate 20 loop iterations per tick for 3 ticks with "Right held"
    let mut total_ticks = 0;
    for _tick in 0..3 {
        // Each tick: run 20 loop iterations (simulating many winit events per tick)
        for _iteration in 0..20 {
            let intent =
                held_move_to_enqueue(engine.queued_intents(), Some(StarstrataInput::Right));
            if let Some(intent) = intent {
                engine.enqueue_move(intent);
            }
            // Queue should never exceed 1 because helper returns None when not empty
            assert!(
                engine.queued_intents() <= 1,
                "queue should not exceed 1 at tick {_tick}, iteration {_iteration}"
            );
        }

        // Now tick the engine (consumes at most one intent)
        engine.tick();
        total_ticks += 1;
        // Player should move exactly 1 tile per tick
        assert_eq!(
            engine.player_position(),
            Some(Position::primary(5 + total_ticks as u16, 5)),
            "after tick {total_ticks}"
        );
    }

    // After 3 ticks, player should be at (8, 5) - moved 3 tiles
    assert_eq!(engine.player_position(), Some(Position::primary(8, 5)));

    // Stop holding the key, tick 2 more times
    // At most 1 more tile should be moved (the intent already queued)
    for _ in 0..2 {
        // No held input now
        let intent = held_move_to_enqueue(engine.queued_intents(), None);
        if let Some(intent) = intent {
            engine.enqueue_move(intent);
        }
        engine.tick();
    }

    // Player should have moved at most 1 more tile (from 8 to 9, but wall at 9 blocks)
    // So final position should be (8, 5) regardless.
    assert_eq!(
        engine.player_position(),
        Some(Position::primary(8, 5)),
        "player should not move past wall after key release"
    );
}

/// How many things only for looks stand about: all on the first level.
fn furnishings(engine: &GameEngine) -> usize {
    let state = engine.sim_state();
    let looks = |c: &ComponentRecord| matches!(c, ComponentRecord::Decoration(kind) if *kind != 1);
    let looks = |e: &&EntityRecord| e.components.iter().any(looks);
    state.entities.iter().filter(looks).count()
}

#[test]
fn demo_scene_render_entities_with_correct_layers() {
    let engine = GameEngine::new_demo_scene();
    let entities = starstrata::render::snapshot::render_entities(&engine);
    let lights = engine.tile_map().fixtures().len();
    let furnishings = furnishings(&engine);

    // On the player's level: 1 player, 5 crew, the items lying about, engineering's
    // reactor (what is stocked is inside the
    // storage units), what decorates it and every wall light, screen and sign
    assert_eq!(lights, 60 + 20 + 23);
    assert_eq!(entities.len(), 7 + LYING.len() + lights + furnishings);

    // Count by sprite/layer
    let player_count = entities
        .iter()
        .filter(|e| e.glyph == '@' && e.layer == 2)
        .count();
    let crew_count = entities
        .iter()
        .filter(|e| e.layer == 1 && e.glyph == 'c')
        .count();
    let reactor_count = entities
        .iter()
        .filter(|e| e.glyph == 'R' && e.layer == 1)
        .count();
    let item_count = entities
        .iter()
        .filter(|e| e.layer == 0 && e.glyph == '!')
        .count();
    let light_count = entities
        .iter()
        .filter(|e| e.layer == 0 && e.glyph == starstrata::render::snapshot::FIXTURE_GLYPH)
        .count();

    assert_eq!(player_count, 1, "exactly 1 player on layer 2");
    assert_eq!(crew_count, 5, "exactly 5 crew on layer 1");
    assert_eq!(reactor_count, 1, "exactly 1 reactor on layer 1");
    assert_eq!(item_count, LYING.len(), "every loose item on layer 0");
    assert_eq!(light_count, lights, "and all that hangs on walls");

    // Verify sorted by ascending layer
    for i in 1..entities.len() {
        assert!(
            entities[i - 1].layer <= entities[i].layer,
            "entities must be sorted by ascending layer"
        );
    }
}

#[test]
fn demo_scene_snapshot_to_grid_has_correct_characters() {
    let engine = GameEngine::new_demo_scene();
    let snapshot = build_snapshot(&engine);
    let grid = snapshot_to_grid(&snapshot);

    // Count characters: 'c' for crew, '!' for items, '@' for player, 'R' for reactor
    // grid is Vec<Vec<char>>, so flatten it
    let c_count = grid.iter().flatten().filter(|&&c| c == 'c').count();
    let excl_count = grid.iter().flatten().filter(|&&c| c == '!').count();
    let at_count = grid.iter().flatten().filter(|&&c| c == '@').count();
    let r_count = grid.iter().flatten().filter(|&&c| c == 'R').count();

    assert_eq!(c_count, 5, "exactly 5 crew ('c')");
    assert_eq!(excl_count, LYING.len(), "every loose item ('!')");
    assert_eq!(at_count, 1, "exactly 1 player ('@')");
    // 'R' is engineering's reactor and the three cable risers (to the reactor
    // hall and the morgue below and the lounge above); a rug and rubbish too.
    assert_eq!(r_count, 6, "1 reactor, 3 risers, a rug and rubbish ('R')");
}

#[test]
fn demo_power_snapshot_unpowered_machines() {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    let snapshot = build_snapshot(&engine);

    // Five reactors supply 600 and everything draws 422 (counted out in
    // `systems/power.rs`): nothing is shed.
    // Only the two suit rooms' pumps, off until somebody goes out, have none.
    assert_eq!(snapshot.power.unpowered_machines, [(66, 91), (122, 94)]);

    assert_eq!(snapshot.power.networks.len(), 1);
    let net = &snapshot.power.networks[0];
    assert_eq!(net.supply, 600);
    assert_eq!(net.demand, 422);
    assert_eq!(net.machines, 90, "the wall lights are not machines");
    assert_eq!(net.powered_machines, 88);
}

#[test]
fn demo_power_switch_off_machine() {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();

    // Place the player at the front of machine (76, 95), south of it: E toggles
    // that machine off.
    if let Some(player) = engine.player() {
        if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
            pos.x = 76;
            pos.y = 96;
        }
        engine.ecs.entity_mut(player).insert(Heading::N);
    }
    engine.enqueue(PlayerCommand::Interact);
    engine.tick();
    assert_eq!(
        engine.tile_map().state(76, 95),
        Some(TileState::Machine { on: false })
    );

    let snapshot = build_snapshot(&engine);
    // The off machine is unpowered; the others stay powered.
    assert_eq!(
        snapshot.power.unpowered_machines,
        [(66, 91), (76, 95), (122, 94)]
    );
}

#[test]
fn demo_power_grid_glyphs() {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    let snapshot = build_snapshot(&engine);
    let grid = snapshot_to_grid(&snapshot);

    // Engineering's three machines are all powered.
    assert_eq!(grid[95][84], 'M');
    assert_eq!(grid[95][76], 'M');
    assert_eq!(grid[95][80], 'M');
}

#[test]
fn demo_rooms_are_lit() {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    let light = engine.light_map();

    // A floor tile in each corner room, far from the player (90, 90), is
    // lit by the wall lights.
    for (x, y) in [(64, 80), (64, 94), (112, 98), (114, 83), (98, 99)] {
        assert!(light.light(x, y).level >= 7, "({x}, {y})");
    }
    // Right under a light, full brightness.
    assert_eq!(light.light(78, 93).level, 15);
}

#[test]
fn light_map_identical_after_save_load() {
    let mut engine = GameEngine::new_demo_scene();
    for _ in 0..5 {
        engine.tick();
    }
    let original = engine.light_map().clone();
    let state = engine.sim_state();
    let loaded = GameEngine::from_sim_state(&state).unwrap();
    let width = loaded.tile_map().width();
    let height = loaded.tile_map().height();
    for y in 0..height {
        for x in 0..width {
            assert_eq!(
                original.light(x, y),
                loaded.light_map().light(x, y),
                "light at ({x}, {y}) differs after save/load"
            );
        }
    }
}
