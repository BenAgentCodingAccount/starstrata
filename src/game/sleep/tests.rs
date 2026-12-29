//! Tests of tiredness, sleep and whose bunk is whose.

use super::*;
use crate::game::defence::Alarm;
use crate::game::mood::Mood;
use crate::game::pawn_orders::PawnOrder;
use crate::game::GameEngine;

/// A new game with nobody possessed, at `hour`.
fn at_hour(hour: u64) -> GameEngine {
    let mut engine = GameEngine::new_game(Defs::builtin().clone(), 1);
    engine.release_player();
    set_hour(&mut engine, hour);
    engine
}

fn set_hour(engine: &mut GameEngine, hour: u64) {
    let day = &engine.defs().day;
    let (ticks, from) = (u64::from(day.hour_ticks), u64::from(day.starts_at));
    engine.ecs.resource_mut::<TickCount>().0 = (hour + 24 - from) % 24 * ticks;
}

fn ticks(engine: &mut GameEngine, n: u32) {
    for _ in 0..n {
        engine.tick();
    }
}

/// The first of the crew, who keeps the day shift.
fn first(engine: &GameEngine) -> Entity {
    engine.roster()[0].who
}

fn level(engine: &GameEngine, who: Entity) -> u8 {
    engine.ecs.get::<Rest>(who).unwrap().pct()
}

fn set_level(engine: &mut GameEngine, who: Entity, pct: u32) {
    engine.ecs.get_mut::<Rest>(who).unwrap().level = pct * RESTED / 100;
}

#[test]
fn everyone_starts_as_rested_as_their_hours_have_them_and_has_a_bunk() {
    let mut engine = at_hour(7);
    ticks(&mut engine, 100);
    let everyone: Vec<Rest> = engine
        .roster()
        .iter()
        .map(|r| engine.ecs.get::<Rest>(r.who).unwrap().clone())
        .collect();
    // The day shift has just got up; the night shift is long awake.
    assert!(everyone[0].pct() >= 90, "{everyone:?}");
    assert!((40..=60).contains(&everyone[2].pct()), "{everyone:?}");
    let mut bunks: Vec<_> = everyone.iter().map(|r| r.bunk.expect("a bunk")).collect();
    bunks.dedup();
    assert_eq!(bunks.len(), 6, "each their own");
}

#[test]
fn a_new_game_starts_with_everyone_s_bunk_given_out_and_the_night_shift_in_theirs() {
    let engine = GameEngine::new_game(Defs::builtin().clone(), 1);
    let mut abed = 0;
    for member in engine.roster() {
        let rest = engine.ecs.get::<Rest>(member.who).unwrap();
        let bunk = rest.bunk.expect("a bunk");
        if is_asleep(&engine.ecs, member.who) {
            abed += 1;
            assert_eq!(engine.ecs.get::<Position>(member.who), Some(&bunk));
        }
    }
    let night = |who: Entity| slot(&engine.ecs, who) == Slot::Sleep;
    let late = engine.roster().iter().filter(|m| night(m.who)).count();
    assert!(abed > 0 && abed == late, "{abed} of {late}");
}

#[test]
fn they_sleep_the_night_in_their_bunk_and_get_up_for_their_shift() {
    let mut engine = at_hour(21);
    let who = first(&engine);
    set_level(&mut engine, who, 40);
    ticks(&mut engine, 600);
    ticks(&mut engine, 300);
    assert!(is_asleep(&engine.ecs, who));
    let bunk = engine.ecs.get::<Rest>(who).unwrap().bunk;
    assert_eq!(engine.ecs.get::<Position>(who).copied(), bunk);
    // They sleep until six, or a little less when rested.
    let mut woke = None;
    for _ in 0..6000 {
        engine.tick();
        if !is_asleep(&engine.ecs, who) {
            woke = Some(engine.ship_time());
            break;
        }
    }
    let woke = woke.expect("they get up");
    assert!((3..=6).contains(&woke.hour), "{woke:?}");
    assert!(level(&engine, who) >= 80, "{}", level(&engine, who));
    assert!(!engine.resting(who));
}

#[test]
fn an_order_and_the_alarm_wake_them() {
    let mut engine = at_hour(23);
    let who = first(&engine);
    ticks(&mut engine, 10);
    set_level(&mut engine, who, 20);
    ticks(&mut engine, 300);
    assert!(is_asleep(&engine.ecs, who));
    let there = engine.ecs.get::<Position>(who).copied().unwrap();
    let to = there.with_xy(there.x + 1, there.y + 2);
    assert!(engine.order(who, PawnOrder::Move(to)));
    ticks(&mut engine, 2);
    assert!(!is_asleep(&engine.ecs, who), "ordered");
    assert!(minds_waking(&engine, who), "short of their sleep");
    engine.ecs.get_mut::<Mood>(who).unwrap().memories.clear();
    ticks(&mut engine, 600);
    assert!(is_asleep(&engine.ecs, who), "back to bed");
    engine.ecs.insert_resource(Alarm(true));
    ticks(&mut engine, 2);
    assert!(!is_asleep(&engine.ecs, who), "the alarm");
    assert!(!minds_waking(&engine, who), "nobody chose to wake them");
}

fn minds_waking(engine: &GameEngine, who: Entity) -> bool {
    let mood = engine.ecs.get::<Mood>(who).unwrap();
    mood.memories.iter().any(|m| m.0 == Cause::WokenEarly)
}

#[test]
fn possessing_someone_wakes_them_and_let_go_they_go_back_to_bed() {
    let asleep_at = |pct: u32| {
        let mut engine = at_hour(23);
        let who = first(&engine);
        ticks(&mut engine, 10);
        set_level(&mut engine, who, 20);
        ticks(&mut engine, 300);
        assert!(is_asleep(&engine.ecs, who));
        set_level(&mut engine, who, pct);
        engine.set_player(who);
        (engine, who)
    };
    let (mut engine, who) = asleep_at(40);
    assert!(!is_asleep(&engine.ecs, who) && !engine.resting(who));
    assert!(minds_waking(&engine, who));
    assert_eq!(level(&engine, who), 40, "what they slept counts");
    ticks(&mut engine, 50);
    assert!(!is_asleep(&engine.ecs, who), "they stay up");
    engine.release_player();
    ticks(&mut engine, 300);
    assert!(is_asleep(&engine.ecs, who));
    let (engine, who) = asleep_at(95);
    assert!(!is_asleep(&engine.ecs, who) && !minds_waking(&engine, who));
}

#[test]
fn possessing_the_downed_leaves_them_lying() {
    let mut engine = at_hour(23);
    let who = first(&engine);
    ticks(&mut engine, 10);
    set_level(&mut engine, who, 20);
    ticks(&mut engine, 300);
    engine.ecs.get_mut::<Body>(who).unwrap().knocked_ticks = 50;
    assert!(is_downed(&engine.ecs, who));
    engine.set_player(who);
    assert!(engine.resting(who) && !minds_waking(&engine, who));
}

#[test]
fn without_a_bunk_they_sleep_on_the_floor_and_mind_it() {
    let mut engine = at_hour(23);
    let who = first(&engine);
    let bunks = tiles_of_ours(engine.grids(), &[TileKind::Bunk]);
    for at in bunks {
        let level = engine.grids_mut().get_mut(at.grid).unwrap();
        let map = &mut level.levels.get_mut(at.z).unwrap().tile_map;
        map.set_tile(at.x, at.y, TileKind::Floor).unwrap();
    }
    ticks(&mut engine, 10);
    set_level(&mut engine, who, 20);
    ticks(&mut engine, 600);
    assert_eq!(engine.ecs.get::<Rest>(who).unwrap().bunk, None);
    assert!(is_asleep(&engine.ecs, who));
    let id = engine.roster()[0].id;
    let minds = |engine: &GameEngine| {
        let words = &engine.defs().mood.thought(Cause::SleptOnFloor).words;
        let sheet = engine.mood_sheet(id).unwrap();
        sheet.thoughts.iter().any(|t| t.words == *words)
    };
    assert!(!minds(&engine));
    set_hour(&mut engine, 6);
    set_level(&mut engine, who, 80);
    ticks(&mut engine, 5);
    assert!(!is_asleep(&engine.ecs, who));
    assert!(minds(&engine));
}

#[test]
fn whoever_cant_go_on_sleeps_at_any_hour_and_takes_no_work() {
    let mut engine = at_hour(10);
    let who = first(&engine);
    ticks(&mut engine, 10);
    set_level(&mut engine, who, 0);
    assert!(!crate::game::clock::is_on_shift(&engine.ecs, who));
    ticks(&mut engine, 600);
    assert!(is_asleep(&engine.ecs, who));
}

#[test]
fn the_possessed_rest_by_lying_down_and_faster_than_crew() {
    let gain = |possessed: bool| {
        let mut engine = at_hour(23);
        let who = first(&engine);
        ticks(&mut engine, 100);
        let bunk = engine.ecs.get::<Rest>(who).unwrap().bunk.unwrap();
        engine.ecs.entity_mut(who).insert(bunk);
        set_level(&mut engine, who, 20);
        if possessed {
            engine.set_player(who);
            engine.enqueue(PlayerCommand::Rest { down: true });
        }
        ticks(&mut engine, 600);
        assert!(is_asleep(&engine.ecs, who));
        level(&engine, who) - 20
    };
    let (crew, own) = (gain(false), gain(true));
    assert!(crew >= 9, "about ten an hour: {crew}");
    assert!(own >= crew * 3 / 2, "{own} against {crew}");
}

#[test]
fn a_bunk_given_away_is_swapped() {
    let mut engine = at_hour(7);
    ticks(&mut engine, 100);
    let crew: Vec<Entity> = engine.roster().iter().map(|r| r.who).collect();
    let bunk = |engine: &GameEngine, i: usize| engine.ecs.get::<Rest>(crew[i]).unwrap().bunk;
    let (a, b) = (bunk(&engine, 0).unwrap(), bunk(&engine, 1).unwrap());
    let id = engine.roster()[0].id;
    assert!(engine.give_bunk(b, id));
    assert_eq!((bunk(&engine, 0), bunk(&engine, 1)), (Some(b), Some(a)));
    assert!(!engine.give_bunk(a.with_xy(1, 1), id), "no bunk there");
    // By hand, from beside it.
    engine.set_player(crew[0]);
    engine.ecs.entity_mut(crew[0]).insert(a);
    let rows = engine.jobs_by_hand(a);
    let own = rows
        .iter()
        .find(|(_, c)| matches!(c, PlayerCommand::TakeBunk { .. }));
    engine.enqueue(own.expect("it can be taken").1);
    ticks(&mut engine, 2);
    assert_eq!((bunk(&engine, 0), bunk(&engine, 1)), (Some(a), Some(b)));
}
