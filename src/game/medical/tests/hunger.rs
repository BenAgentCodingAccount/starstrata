//! Going hungry, weak and starving; eating; feeding someone.

use super::*;
use crate::game::allegiance::Allegiance;
use crate::game::grid::GridOwner;
use crate::game::medical::hunger::Appetite;
use crate::game::medical::injury_step_ticks;
use crate::game::skills::{rate, Work};
use crate::game::view::{AlertKind, HealthStatus};

const RATION: u16 = 2;

fn body(engine: &GameEngine, who: Entity) -> Body {
    engine.ecs.get::<Body>(who).unwrap().clone()
}

fn set(engine: &mut GameEngine, who: Entity, hunger: u32, starved: u32) {
    let mut body = engine.ecs.get_mut::<Body>(who).unwrap();
    (body.hunger, body.starved) = (hunger, starved);
}

#[test]
fn hunger_grows_a_second_at_a_time_and_only_in_the_players_people() {
    let mut engine = engine_with_test_room();
    engine.release_player();
    spawn_crew_at(&mut engine, 2, 2);
    spawn_crew_at(&mut engine, 5, 5);
    let ours = crew_entity_at(&mut engine, 2, 2).unwrap();
    let other = crew_entity_at(&mut engine, 5, 5).unwrap();
    engine
        .ecs
        .entity_mut(other)
        .insert(Allegiance(GridOwner::Faction(1)));
    for _ in 0..100 {
        engine.tick();
    }
    assert_eq!(body(&engine, ours).hunger, 10);
    assert_eq!(body(&engine, other).hunger, 0);
    assert!(body(&engine, ours).is_unhurt());
}

#[test]
fn the_weak_are_slow_and_the_starving_die_unless_fed() {
    let mut engine = engine_with_test_room();
    let who = engine.player().unwrap();
    engine.tick();
    let well = rate(&engine.ecs, who, Work::Build);
    set(&mut engine, who, 1500, 0);
    assert_eq!(
        body(&engine, who).appetite(&engine.defs().medical),
        Appetite::Weak
    );
    assert_eq!(injury_step_ticks(&engine.ecs, who), 1);
    assert_eq!(rate(&engine.ecs, who, Work::Build), well * 70 / 100);
    let kinds = |e: &GameEngine| e.alerts().iter().map(|a| a.kind).collect::<Vec<_>>();
    assert!(kinds(&engine).contains(&AlertKind::Hunger));
    assert!(kinds(&engine).contains(&AlertKind::LowFood));

    set(&mut engine, who, 2399, 0);
    for _ in 0..1000 {
        engine.tick();
    }
    let starving = body(&engine, who);
    assert_eq!((starving.hunger, starving.starved), (2400, 1500));
    let statuses = engine.health_of(who).unwrap().statuses;
    assert!(statuses.contains(&HealthStatus::Starving));
    for _ in 0..15_000 {
        engine.tick();
    }
    assert!(body(&engine, who).dead, "in the end");
}

#[test]
fn a_meal_is_eaten_in_a_while_and_brings_the_starving_back() {
    let mut engine = engine_with_test_room();
    let who = engine.player().unwrap();
    engine.tick();
    strip(&mut engine, who);
    give(&mut engine, who, RATION, 3);
    let eat = |engine: &mut GameEngine| {
        let stack = crate::game::equipment::carried::active_stack(&engine.ecs, who).unwrap();
        let item = engine.ecs.get::<PersistId>(stack).unwrap().0;
        engine.enqueue(PlayerCommand::Treat {
            item,
            part: BodyPart::Chest,
            patient: None,
        });
        for _ in 0..51 {
            engine.tick();
        }
    };
    set(&mut engine, who, 100, 0);
    eat(&mut engine);
    assert_eq!(held(&engine, who, RATION), 3, "full");
    set(&mut engine, who, 2400, 4000);
    eat(&mut engine);
    assert_eq!(held(&engine, who, RATION), 2);
    let now = body(&engine, who);
    assert!((1500..1510).contains(&now.hunger), "{}", now.hunger);
    assert!(now.starved < 1100);
    eat(&mut engine);
    for _ in 0..400 {
        engine.tick();
    }
    assert_eq!(body(&engine, who).starved, 0, "it wears off once fed");
}

#[test]
fn a_good_meal_does_some_good_for_a_while() {
    use crate::game::defs::Boost;
    let mut engine = engine_with_test_room();
    let who = engine.player().unwrap();
    engine.tick();
    let (build, aim) = (Work::Build, Work::Shooting);
    let rates = |e: &GameEngine| (rate(&e.ecs, who, build), rate(&e.ecs, who, aim));
    let plain = rates(&engine);
    let give = |e: &mut GameEngine, boost| {
        e.ecs.get_mut::<Body>(who).unwrap().boost = Some((boost, 3));
    };
    give(&mut engine, Boost::Energy);
    assert_eq!(rates(&engine), (plain.0 * 120 / 100, plain.1));
    assert!(body(&engine, who).is_unhurt());
    give(&mut engine, Boost::Steady);
    assert_eq!(rates(&engine), (plain.0, plain.1 * 125 / 100));

    give(&mut engine, Boost::Mending);
    let status = engine.health_of(who).unwrap().statuses;
    assert!(status.contains(&HealthStatus::Mending));
    let def = engine.defs().medical.clone();
    let mut hurt = body(&engine, who);
    hurt.hurt(&def, DamageKind::Brute, Some(BodyPart::Chest), 1000);
    let mut plain = hurt.clone();
    plain.boost = None;
    let after = |engine: &mut GameEngine, start: Body| {
        *engine.ecs.get_mut::<Body>(who).unwrap() = start;
        for _ in 0..50 {
            engine.tick();
        }
        body(engine, who)
    };
    let without = after(&mut engine, plain);
    let with = after(&mut engine, hurt);
    assert_eq!(with.damage() + 15, without.damage(), "three seconds of it");
    assert_eq!(with.boost, None, "it wears off");
}

#[test]
fn the_last_good_meal_counts_and_plain_food_leaves_it() {
    use crate::game::defs::Boost;
    let defs = Defs::builtin();
    let mut body = Body::default();
    let mut eat = |kind: u16| {
        let food = defs.item(kind).unwrap().food.clone().unwrap();
        body.eat(&defs.medical, &food);
        body.boost
    };
    assert_eq!(eat(RATION), None);
    assert_eq!(eat(130), Some((Boost::Steady, 600)));
    assert_eq!(eat(RATION), Some((Boost::Steady, 600)));
    assert_eq!(eat(131), Some((Boost::Energy, 900)));
}
