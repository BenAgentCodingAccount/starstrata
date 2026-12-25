//! The hungry fetch food and eat it.

use super::*;
use crate::game::medical::Body;

const RATION: u16 = 2;

fn hunger(engine: &GameEngine, who: Entity) -> u32 {
    engine.ecs.get::<Body>(who).unwrap().hunger
}

fn starve_to(engine: &mut GameEngine, who: Entity, hunger: u32) {
    engine.ecs.get_mut::<Body>(who).unwrap().hunger = hunger;
}

/// [`room`], with `count` rations at (7, 7).
fn larder(count: u16) -> (GameEngine, Entity, Entity) {
    let (mut engine, who) = room();
    let food = engine.defs().new_item(RATION, count);
    let food = engine.spawn_with_id((Position::primary(7, 7), food));
    engine.tick();
    (engine, who, food)
}

#[test]
fn the_hungry_fetch_one_and_eat_it() {
    let (mut engine, who, food) = larder(5);
    for _ in 0..50 {
        engine.tick();
    }
    assert_eq!(job(&engine, who), None, "not hungry yet");
    starve_to(&mut engine, who, 700);
    let fed = |e: &mut GameEngine| hunger(e, who) < 100;
    assert!(until(&mut engine, 400, fed), "never ate");
    assert_eq!(count(&engine, food), Some(4));
    assert_eq!(held(&engine, who, RATION), 0);
    engine.tick();
    assert_eq!(job(&engine, who), None);
    assert!(claims(&mut engine).is_empty());
}

#[test]
fn the_very_hungry_eat_until_they_are_not() {
    let (mut engine, who, food) = larder(5);
    starve_to(&mut engine, who, 2300);
    let fed = |e: &mut GameEngine| hunger(e, who) < 600;
    assert!(until(&mut engine, 800, fed));
    assert_eq!(count(&engine, food), Some(3), "two of them");
}

#[test]
fn what_they_carry_is_eaten_first_and_then_they_work() {
    let (mut engine, who, food) = larder(5);
    stored_steel(&mut engine, (7, 2), 5);
    give(&mut engine, who, RATION, 1);
    starve_to(&mut engine, who, 700);
    let eats =
        |e: &mut GameEngine| job(e, who).is_some_and(|j| matches!(j.job, JobKind::Eat { .. }));
    assert!(until(&mut engine, 6, eats));
    blueprint(&mut engine, (3, 6), wall());
    let fed = |e: &mut GameEngine| hunger(e, who) < 100;
    assert!(until(&mut engine, 80, fed), "at once, from the hand");
    assert_eq!(count(&engine, food), Some(5));
    assert!(until(&mut engine, 1500, |e| tile(e, 3, 6) == TileKind::Wall));
}

#[test]
fn a_meal_begun_goes_on_after_a_save() {
    let (mut engine, who, _) = larder(5);
    starve_to(&mut engine, who, 700);
    until_carrying(&mut engine, who);
    engine.tick();
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    for _ in 0..80 {
        engine.tick();
        loaded.tick();
    }
    assert!(hunger(&engine, who) < 100);
    assert_eq!(engine.canonical_hash(), loaded.canonical_hash());
}

#[test]
fn the_best_food_goes_first_but_the_starving_take_the_nearest() {
    const PIZZA: u16 = 131;
    for (hunger, left) in [(700, (1, 0)), (2400, (0, 1))] {
        let (mut engine, who, _) = larder(1);
        let pizza = engine.defs().new_item(PIZZA, 1);
        let far = Position::primary(8, 8);
        engine.spawn_with_id((far, pizza));
        starve_to(&mut engine, who, hunger);
        let there = |e: &GameEngine, kind: u16| {
            let all = crate::game::read::with::<Item>(&e.ecs);
            let of = all.filter(|(_, i)| i.item_type_id == kind);
            of.map(|(_, i)| i.stack_count).sum::<u16>()
        };
        for _ in 0..600 {
            engine.tick();
            if there(&engine, 2) + there(&engine, PIZZA) == 1 {
                break;
            }
        }
        assert_eq!((there(&engine, 2), there(&engine, PIZZA)), left);
    }
}
