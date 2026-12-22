//! Crew slowed by what they carry: the extra ticks per step for carried
//! mass (`encumbrance.ron`) add to `MoveSpeed::ticks_per_step`.

use crate::game::equipment::{rules::pick_up, Equipment};
use crate::game::test_support::*;
use crate::game::GameEngine;

/// The tick numbers (from 1) on which the crew member at the start of a
/// three-step path right from (3, 4), clear of the player, stood somewhere new, carrying
/// `steel` Steel Sheets (1 kg each) in their hands.
fn crew_step_ticks(steel: u16) -> Vec<u64> {
    let mut engine = GameEngine::new_with_test_room();
    spawn_crew_at(&mut engine, 3, 4);
    let crew = crew_entity_at(&mut engine, 3, 4).unwrap();
    engine.ecs.entity_mut(crew).insert(Equipment::default());
    let mut left = steel;
    while left > 0 {
        let item = engine.defs().new_item(4, left);
        left -= item.stack_count;
        let at = crate::game::world::Position::primary(3, 4);
        let e = crate::game::spawn_with_id(&mut engine.ecs, (at, item));
        pick_up(&mut engine.ecs, crew, e, u16::MAX).unwrap();
    }
    // Claimed for some work, or they would put it down.
    for held in crate::game::equipment::carried::carried(&engine.ecs, crew) {
        crate::game::reservations::reserve(&mut engine.ecs, held.item, 999, None);
    }
    set_crew_path(&mut engine, 3, 4, vec![(4, 4), (5, 4), (6, 4)]);
    let mut steps = Vec::new();
    let mut x = 3;
    for t in 1..=12 {
        engine.tick();
        if crew_at(&mut engine, x + 1, 4) {
            x += 1;
            steps.push(t);
        }
    }
    steps
}

#[test]
fn unloaded_crew_keep_their_speed() {
    assert_eq!(crew_step_ticks(0), vec![1, 4, 7]);
    assert_eq!(crew_step_ticks(20), vec![1, 4, 7], "exactly the soft limit");
}

#[test]
fn loaded_crew_take_the_extra_ticks_on_every_step() {
    // 25 kg: 1 extra tick, so 4 ticks a step at speed 3.
    assert_eq!(crew_step_ticks(25), vec![1, 5, 9]);
    // 35 kg: 2 extra.
    assert_eq!(crew_step_ticks(35), vec![1, 6, 11]);
}
