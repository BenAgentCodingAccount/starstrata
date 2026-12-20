//! Tests of the player's facing and movement systems.

use super::*;
use crate::game::test_support::*;

#[test]
fn player_moves_right_when_floor_ahead() {
    let mut engine = engine_with_test_room();
    engine.enqueue_move(MoveIntent::right());
    engine.tick();
    assert_eq!(engine.player_position(), Some(Position::primary(6, 5)));
    assert_eq!(engine.tick_count(), 1);
}

#[test]
fn move_into_wall_is_dropped() {
    let mut engine = engine_with_test_room();
    for _ in 0..4 {
        engine.enqueue_move(MoveIntent::left());
        engine.tick();
    }
    assert_eq!(engine.player_position(), Some(Position::primary(1, 5)));
    engine.enqueue_move(MoveIntent::left());
    engine.tick();
    assert_eq!(engine.player_position(), Some(Position::primary(1, 5)));
    assert_eq!(engine.tick_count(), 5);
}

#[test]
fn out_of_bounds_intent_is_dropped() {
    let mut engine = engine_with_test_room();
    for _ in 0..6 {
        engine.enqueue_move(MoveIntent::left());
        engine.tick();
    }
    assert_eq!(engine.player_position(), Some(Position::primary(1, 5)));
    assert_eq!(engine.tick_count(), 6);
}

#[test]
fn door_opens_when_moved_into() {
    let mut engine = GameEngine::new_demo_scene();

    // Move player to (103, 92) - just north of the Door at (103, 93)
    if let Some(player) = engine.player() {
        if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
            pos.x = 103;
            pos.y = 92;
        }
    }

    // First move down into the closed Door at (103, 93) - should open it
    engine.enqueue_move(MoveIntent::down());
    engine.tick();

    // Player should still be at (103, 92) because door was closed
    assert_eq!(engine.player_position(), Some(Position::primary(103, 92)));
    // Door should now be open
    assert!(!engine.tile_map().is_blocked(103, 93));
    assert_eq!(
        engine.tile_map().state(103, 93),
        Some(crate::game::world::TileState::Door { open: true })
    );

    // Second move down should enter the doorway
    engine.enqueue_move(MoveIntent::down());
    engine.tick();
    assert_eq!(engine.player_position(), Some(Position::primary(103, 93)));
}

#[test]
fn blocked_move_updates_facing() {
    let mut engine = engine_with_test_room();

    // Player starts at (5,5), facing down by default
    // Try to move left into wall at x=0 - blocked but facing should update
    for _ in 0..5 {
        engine.enqueue_move(MoveIntent::left());
        engine.tick();
    }

    // Player at x=1, facing should be left (-1, 0)
    if let Some(player) = engine.player() {
        let facing = engine.ecs.get::<Heading>(player).copied();
        assert_eq!(facing, Some(Heading::W));
    }
}

#[test]
fn demo_scene_door_at_103_93_blocks_player() {
    let mut engine = GameEngine::new_demo_scene();

    if let Some(player) = engine.player() {
        if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
            pos.x = 103;
            pos.y = 92;
        }
    }

    engine.enqueue_move(MoveIntent::down());
    engine.tick();

    assert_eq!(engine.player_position(), Some(Position::primary(103, 92)));
}

#[test]
fn demo_scene_airlock_at_116_90_blocks_player() {
    let mut engine = GameEngine::new_demo_scene();

    if let Some(player) = engine.player() {
        if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
            pos.x = 115;
            pos.y = 90;
        }
    }

    engine.enqueue_move(MoveIntent::right());
    engine.tick();

    assert_eq!(engine.player_position(), Some(Position::primary(115, 90)));
}

#[test]
fn face_turns_in_place_without_moving() {
    let mut engine = GameEngine::new_with_test_room();
    let start = engine.player_position().unwrap();
    engine.enqueue(PlayerCommand::Face { dx: -1, dy: 0 });
    engine.tick();
    assert_eq!(
        engine.player_position(),
        Some(start),
        "turning doesn't move"
    );
    assert_eq!(engine.player_facing(), Some(Heading::W));
}

#[test]
fn face_ignores_a_non_unit_direction() {
    let mut engine = GameEngine::new_with_test_room();
    let before = engine.player_facing();
    engine.enqueue(PlayerCommand::Face { dx: 1, dy: 1 });
    engine.enqueue(PlayerCommand::Face { dx: 0, dy: 0 });
    engine.tick();
    engine.tick();
    assert_eq!(engine.player_facing(), before);
    assert_eq!(engine.queued_intents(), 0, "bad turns are still consumed");
}

#[test]
fn face_does_not_use_up_the_tick() {
    // A turn followed by a move both happen in one tick.
    let mut engine = GameEngine::new_with_test_room();
    let start = engine.player_position().unwrap();
    engine.enqueue(PlayerCommand::Face { dx: -1, dy: 0 });
    engine.enqueue_move(MoveIntent::right());
    engine.tick();
    assert_eq!(
        engine.player_position(),
        Some(Position::primary(start.x + 1, start.y))
    );
    assert_eq!(engine.player_facing(), Some(Heading::E));
    assert_eq!(engine.queued_intents(), 0);
}

/// Walking down the demo's stairs is a move of its own: run alone (no
/// fall system after it), the step from the landing lands on the
/// stairs, never on the open stairwell above them.
#[test]
fn walking_down_from_the_landing_steps_onto_the_stairs() {
    let (sx, sy) = crate::game::demo_levels::STAIRWELL;
    let mut engine = GameEngine::new_demo_scene();
    let player = engine.player().unwrap();
    let landing = Position::new(crate::game::GridId::PRIMARY, sx, sy - 1, 1);
    *engine.ecs.get_mut::<Position>(player).unwrap() = landing;
    let stairs = Position::new(crate::game::GridId::PRIMARY, sx, sy, 0);
    assert_eq!(
        vertical::stairs_down(engine.grids(), engine.defs(), landing, Heading::S),
        Some(stairs)
    );
    assert_eq!(
        vertical::stairs_down(engine.grids(), engine.defs(), landing, Heading::E),
        None,
        "only downhill"
    );
    let order = crate::game::orders::ActorCommand {
        actor: engine.player().unwrap(),
        command: PlayerCommand::Move(MoveIntent::down()),
    };
    let mut orders = engine
        .ecs
        .resource_mut::<crate::game::orders::TickCommands>();
    orders.0.push(order);
    movement_system(&mut engine.ecs);
    assert_eq!(engine.player_position(), Some(stairs));
}
