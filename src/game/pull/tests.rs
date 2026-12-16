//! Tests of pulling: taking hold, following, letting go.

use super::*;
use crate::game::test_support::*;
use crate::game::world::{MoveIntent, PlayerCommand};
use crate::game::GameEngine;

/// A box lying at `(x, y)` in the test room, and its `PersistId`.
fn box_at(engine: &mut GameEngine, x: u16, y: u16) -> (Entity, u64) {
    let item = engine.defs().new_item(19, 1);
    let e = engine.spawn_with_id((Position::primary(x, y), item));
    (e, engine.ecs.get::<PersistId>(e).unwrap().0)
}

fn pull(engine: &mut GameEngine, target: Option<u64>) {
    engine.enqueue(PlayerCommand::Pull { target });
    engine.tick();
}

fn step(engine: &mut GameEngine, intent: MoveIntent) {
    engine.enqueue_move(intent);
    engine.tick();
}

fn held(engine: &GameEngine) -> Option<u64> {
    pulling(&engine.ecs, engine.player().unwrap())
}

#[test]
fn a_pulled_box_follows_into_the_tile_you_left() {
    let mut engine = engine_with_test_room();
    // The player stands at (5, 5).
    let (crate_, id) = box_at(&mut engine, 6, 5);
    pull(&mut engine, Some(id));
    assert_eq!(held(&engine), Some(id));
    step(&mut engine, MoveIntent::left());
    assert_eq!(player_pos(&engine), Position::primary(4, 5));
    assert_eq!(
        engine.ecs.get::<Position>(crate_),
        Some(&Position::primary(5, 5))
    );
    step(&mut engine, MoveIntent::left());
    assert_eq!(
        engine.ecs.get::<Position>(crate_),
        Some(&Position::primary(4, 5))
    );
    assert_eq!(engine.pulled_by(engine.player().unwrap()).unwrap().0, id);
}

#[test]
fn walking_onto_a_pulled_box_leaves_it_under_you_still_held() {
    let mut engine = engine_with_test_room();
    // The player stands at (5, 5), the box beside them at (6, 5).
    let (crate_, id) = box_at(&mut engine, 6, 5);
    pull(&mut engine, Some(id));
    step(&mut engine, MoveIntent::right());
    assert_eq!(player_pos(&engine), Position::primary(6, 5));
    assert_eq!(
        engine.ecs.get::<Position>(crate_),
        Some(&Position::primary(6, 5)),
        "not pushed off: it shares the tile"
    );
    assert_eq!(held(&engine), Some(id), "still held");
    // The next step brings it along again, one behind.
    step(&mut engine, MoveIntent::right());
    assert_eq!(player_pos(&engine), Position::primary(7, 5));
    assert_eq!(
        engine.ecs.get::<Position>(crate_),
        Some(&Position::primary(6, 5))
    );
    step(&mut engine, MoveIntent::right());
    assert_eq!(
        engine.ecs.get::<Position>(crate_),
        Some(&Position::primary(7, 5))
    );
    assert_eq!(held(&engine), Some(id));
}

#[test]
fn only_something_beside_you_can_be_pulled() {
    let mut engine = engine_with_test_room();
    let (_, far) = box_at(&mut engine, 8, 5);
    pull(&mut engine, Some(far));
    assert_eq!(held(&engine), None);
    pull(&mut engine, Some(9999));
    assert_eq!(held(&engine), None);
}

#[test]
fn letting_go_leaves_it_behind() {
    let mut engine = engine_with_test_room();
    let (crate_, id) = box_at(&mut engine, 5, 6);
    pull(&mut engine, Some(id));
    pull(&mut engine, None);
    assert_eq!(held(&engine), None);
    step(&mut engine, MoveIntent::up());
    assert_eq!(
        engine.ecs.get::<Position>(crate_),
        Some(&Position::primary(5, 6))
    );
}

#[test]
fn the_hold_breaks_when_it_is_no_longer_beside_you() {
    let mut engine = engine_with_test_room();
    let (crate_, id) = box_at(&mut engine, 6, 5);
    pull(&mut engine, Some(id));
    engine
        .ecs
        .entity_mut(crate_)
        .insert(Position::primary(9, 5));
    step(&mut engine, MoveIntent::left());
    assert_eq!(held(&engine), None);
    assert_eq!(
        engine.ecs.get::<Position>(crate_),
        Some(&Position::primary(9, 5))
    );
}

#[test]
fn picking_it_up_ends_the_pull() {
    let mut engine = engine_with_test_room();
    let (_, id) = box_at(&mut engine, 5, 5);
    pull(&mut engine, Some(id));
    engine.enqueue(PlayerCommand::PickUp { item: id, count: 1 });
    engine.tick();
    step(&mut engine, MoveIntent::left());
    assert_eq!(held(&engine), None);
}

#[test]
fn a_crew_member_follows_and_a_downed_puller_lets_go() {
    use crate::game::medical::{BodyPart, DamageKind};
    let mut engine = GameEngine::new_demo_scene();
    let player = engine.player().unwrap();
    let mut crew: Vec<(u64, Entity)> =
        crate::game::read::with::<crate::game::test_room::Crew>(&engine.ecs)
            .map(|(e, _)| (e.get::<PersistId>().unwrap().0, e.id()))
            .collect();
    crew.sort_unstable();
    let (id, mate) = crew[0];
    // Stand them in the corridor, the player just east.
    engine
        .ecs
        .entity_mut(mate)
        .insert(Position::primary(80, 90));
    engine
        .ecs
        .entity_mut(mate)
        .remove::<crate::game::world::Routine>();
    engine
        .ecs
        .entity_mut(player)
        .insert(Position::primary(81, 90));
    pull(&mut engine, Some(id));
    step(&mut engine, MoveIntent::right());
    assert_eq!(
        engine.ecs.get::<Position>(mate),
        Some(&Position::primary(81, 90))
    );
    assert!(engine.ecs.get::<Path>(mate).is_none_or(|p| p.0.is_empty()));
    engine.enqueue(PlayerCommand::DebugHurt {
        kind: DamageKind::Brute,
        part: Some(BodyPart::Head),
        amount: 20000,
    });
    engine.tick();
    engine.tick();
    assert_eq!(held(&engine), None, "down, they let go");
}
