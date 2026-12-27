//! Tests of the ship's clock and people's hours.

use super::*;
use crate::game::jobs::{JobAssignment, JobKind};
use crate::game::GameEngine;

fn at_hour(engine: &mut GameEngine, hour: u64) {
    let day = &engine.defs().day;
    let (ticks, from) = (u64::from(day.hour_ticks), u64::from(day.starts_at));
    engine.ecs.resource_mut::<TickCount>().0 = (hour + 24 - from) % 24 * ticks;
}

#[test]
fn the_clock_goes_round_and_counts_days() {
    let day = &Defs::builtin().day;
    let time = |tick| {
        let t = time_at(day, tick);
        (t.day, t.hour, t.minute)
    };
    assert_eq!(time(0), (1, 7, 0));
    assert_eq!(time(9), (1, 7, 0));
    assert_eq!(time(300), (1, 7, 30));
    assert_eq!(time(17 * 600 - 1), (1, 23, 59));
    assert_eq!(time(17 * 600), (2, 0, 0));
    assert_eq!(time(24 * 600), (2, 7, 0));
}

#[test]
fn a_shift_sleeps_eight_hours_and_somebody_is_always_working() {
    let day = &Defs::builtin().day;
    let all: Vec<_> = day.shifts.iter().map(|s| day.hours_of(s)).collect();
    for hours in &all {
        assert_eq!(hours.iter().filter(|&&s| s == Slot::Sleep).count(), 8);
    }
    for hour in 0..HOURS {
        let doing = |slot| all.iter().filter(|h| h[hour] == slot).count();
        assert_eq!(doing(Slot::Sleep), 1, "at {hour}");
        assert!(doing(Slot::Work) >= 1, "at {hour}");
    }
}

#[test]
fn a_new_games_crew_are_spread_over_the_shifts() {
    let engine = GameEngine::new_game(Defs::builtin().clone(), 1);
    let rows = engine.schedules();
    let mut kept = [0; 3];
    for row in &rows {
        kept[row.shift.expect("they keep one of the shifts")] += 1;
    }
    assert_eq!(kept, [2, 2, 2]);
    // The one the game starts in keeps the day.
    let me = engine.player_id().unwrap();
    let mine = rows.iter().find(|r| r.id == me).unwrap();
    assert_eq!(mine.shift, Some(0));
}

#[test]
fn only_those_on_shift_take_jobs_off_the_board() {
    let mut engine = GameEngine::new_demo_scene();
    engine.release_player();
    let ids: Vec<(u64, Entity)> = engine.roster().iter().map(|r| (r.id, r.who)).collect();
    let working = |engine: &GameEngine| {
        let own = |a: &&JobAssignment| !matches!(a.job, JobKind::Eat { .. });
        let job = |who| engine.ecs.get::<JobAssignment>(who).filter(own);
        ids.iter().filter(|&&(_, who)| job(who).is_some()).count()
    };
    for &(id, _) in &ids {
        assert!(engine.set_shift(id, 0));
    }
    at_hour(&mut engine, 20);
    for _ in 0..200 {
        engine.tick();
        assert_eq!(working(&engine), 0, "free time");
    }
    at_hour(&mut engine, 9);
    for _ in 0..50 {
        engine.tick();
    }
    assert!(working(&engine) > 0, "there is work to do");
}

#[test]
fn one_hour_can_be_changed_and_only_for_the_players_people() {
    let mut engine = GameEngine::new_demo_scene();
    let id = engine.player_id().unwrap();
    // Without a schedule they were always at work.
    assert!(engine.set_hour(id, 3, Slot::Free));
    let row = engine.schedules().into_iter().find(|r| r.id == id).unwrap();
    assert_eq!(row.hours[3], Slot::Free);
    assert_eq!(row.hours[4], Slot::Work);
    assert_eq!(row.shift, None, "none of the shifts any more");
    assert!(!engine.set_hour(id, 24, Slot::Free));
    assert!(!engine.set_shift(id, 9));
    assert!(!engine.set_shift(9999, 0));
}
