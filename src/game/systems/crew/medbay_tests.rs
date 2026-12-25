//! Tests of the crew's reaction to bleeding: to the medbay, wait,
//! back. That is for bleeds small enough to clot; for worse they are looked
//! after (`game/jobs/care`).

use bevy_ecs::entity::Entity;

use crate::game::medical::{Body, BodyPart};
use crate::game::world::{Path, Position, Routine};
use crate::game::GameEngine;

/// The first crew member by `PersistId`, and their medbay spot.
fn first_crew(engine: &GameEngine) -> (Entity, Position) {
    let who = crate::game::test_support::station_crew(engine)[0];
    let index = engine.ecs.get::<Routine>(who).unwrap().def_index;
    let medbay = engine
        .defs()
        .routine(index)
        .unwrap()
        .medbay
        .expect("a medbay");
    (who, medbay.position())
}

/// Set how fast `who`'s left arm bleeds (0 stops it).
fn bleed(engine: &mut GameEngine, who: Entity, rate: u32) {
    let mut body = engine.ecs.get::<Body>(who).unwrap().clone();
    body.bleeding[BodyPart::LeftArm.index()] = rate;
    engine.ecs.entity_mut(who).insert(body);
}

fn path_end(engine: &GameEngine, who: Entity) -> Option<Position> {
    engine
        .ecs
        .get::<Path>(who)
        .and_then(|p| p.0.last().copied())
}

#[test]
fn bleeding_crew_head_for_the_medbay_and_back_once_it_stops() {
    let mut engine = GameEngine::new_demo_scene();
    let (who, medbay) = first_crew(&engine);
    bleed(&mut engine, who, 19);
    engine.tick();
    assert_eq!(path_end(&engine, who), Some(medbay));
    bleed(&mut engine, who, 0);
    engine.tick();
    assert_ne!(path_end(&engine, who), Some(medbay), "the way back");
}

#[test]
fn at_the_medbay_they_wait_without_wandering() {
    let mut engine = GameEngine::new_demo_scene();
    let (who, medbay) = first_crew(&engine);
    engine.ecs.entity_mut(who).insert(medbay);
    if let Some(mut path) = engine.ecs.get_mut::<Path>(who) {
        path.0.clear();
    }
    bleed(&mut engine, who, 19);
    for _ in 0..200 {
        engine.tick();
    }
    assert!(engine.ecs.get::<Body>(who).unwrap().is_bleeding());
    assert_eq!(engine.ecs.get::<Position>(who), Some(&medbay));
}
