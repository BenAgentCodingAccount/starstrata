use super::*;
use crate::game::test_support::*;

/// A scene a second in, so that everyone has a mood, and the possessed.
fn scene() -> (GameEngine, Entity) {
    let mut engine = GameEngine::new_demo_scene();
    second(&mut engine);
    let who = engine.player().unwrap();
    (engine, who)
}

fn second(engine: &mut GameEngine) {
    for _ in 0..10 {
        engine.tick();
    }
}

fn causes(engine: &GameEngine, who: Entity) -> Vec<Cause> {
    let all = thoughts(&engine.ecs, engine.grids(), who);
    all.iter().map(|t| t.cause).collect()
}

fn mood(engine: &GameEngine, who: Entity) -> &Mood {
    engine.ecs.get::<Mood>(who).unwrap()
}

#[test]
fn only_the_player_s_people_have_moods_a_little_above_the_middle() {
    let (engine, who) = scene();
    assert_eq!(mood(&engine, who).points(), 55);
    let with_mood = read::with::<Mood>(&engine.ecs).count();
    assert_eq!(with_mood, engine.roster().len());
}

#[test]
fn mood_drifts_to_the_sum_of_the_thoughts() {
    let (mut engine, who) = scene();
    let weak = engine.defs().medical.hunger.weak;
    engine.ecs.get_mut::<Body>(who).unwrap().hunger = weak;
    assert!(causes(&engine, who).contains(&Cause::Weak));
    let all = thoughts(&engine.ecs, engine.grids(), who);
    let to = heading_for(&engine.ecs, who, &all);
    assert!(to <= 40);
    let before = mood(&engine, who).level;
    second(&mut engine);
    assert_eq!(mood(&engine, who).level, before - 15, "a step at a time");
    engine.ecs.get_mut::<Mood>(who).unwrap().level = u32::from(to) * 100 + 5;
    second(&mut engine);
    assert_eq!(mood(&engine, who).points(), to, "and no further");
}

#[test]
fn the_others_mourn_a_death_once_and_each_death_counts() {
    let (mut engine, who) = scene();
    let crew: Vec<Entity> = engine.roster().iter().map(|r| r.who).collect();
    let others: Vec<Entity> = crew.into_iter().filter(|&e| e != who).collect();
    let mourned = |engine: &GameEngine| {
        let died = |c: &&Cause| **c == Cause::CrewmateDied;
        causes(engine, who).iter().filter(died).count()
    };
    engine.ecs.get_mut::<Body>(others[0]).unwrap().dead = true;
    second(&mut engine);
    second(&mut engine);
    assert_eq!(mourned(&engine), 1);
    engine.ecs.get_mut::<Body>(others[1]).unwrap().dead = true;
    second(&mut engine);
    assert_eq!(mourned(&engine), 2);
}

#[test]
fn the_last_meal_counts_and_fades() {
    let (mut engine, who) = scene();
    let food = |taste| FoodDef {
        feeds: 100,
        ticks: 10,
        taste,
        boost: None,
    };
    ate(&mut engine.ecs, who, &food(0));
    ate(&mut engine.ecs, who, &food(3));
    ate(&mut engine.ecs, who, &food(1));
    let secs = engine.defs().mood.thought(Cause::FineMeal).secs;
    assert_eq!(mood(&engine, who).memories, [(Cause::FineMeal, secs)]);
    engine.ecs.get_mut::<Mood>(who).unwrap().memories[0].1 = 1;
    second(&mut engine);
    assert!(mood(&engine, who).memories.is_empty());
}

#[test]
fn a_fire_and_a_body_in_sight_weigh_on_them() {
    let (mut engine, who) = scene();
    let at = *engine.ecs.get::<Position>(who).unwrap();
    assert!(!causes(&engine, who).contains(&Cause::Fire));
    let fire = TileFire {
        left: 50,
        sparks: true,
    };
    engine.ecs.spawn((fire, at));
    let dead = Body {
        dead: true,
        ..Body::whole(Default::default())
    };
    engine.ecs.spawn((dead, at));
    let now = causes(&engine, who);
    assert!(now.contains(&Cause::Fire) && now.contains(&Cause::Body));
}

#[test]
fn mood_sets_the_pace_of_work_but_not_the_odds_of_surgery() {
    use crate::game::skills::rate;
    let (mut engine, who) = scene();
    let at = |engine: &mut GameEngine, points: u32, work| {
        engine.ecs.get_mut::<Mood>(who).unwrap().level = points * 100;
        rate(&engine.ecs, who, work)
    };
    let plain = at(&mut engine, 55, Work::Build);
    assert_eq!(at(&mut engine, 29, Work::Build), plain * 85 / 100);
    assert_eq!(at(&mut engine, 70, Work::Build), plain * 110 / 100);
    let odds = at(&mut engine, 55, Work::Surgery);
    assert_eq!(at(&mut engine, 5, Work::Surgery), odds);
}

#[test]
fn moods_are_saved() {
    let (mut engine, who) = scene();
    remember(&mut engine.ecs, who, Cause::Raided);
    let state = engine.sim_state();
    let loaded = GameEngine::from_sim_state(&state).unwrap();
    assert_eq!(loaded.sim_state(), state);
    let again = loaded.player().unwrap();
    assert_eq!(mood(&loaded, again), mood(&engine, who));
}
