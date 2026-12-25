//! Tests of skills: starting levels, the job gate and tie-break, the
//! possessed person's rate, the failure roll, aim, and saves.

use super::*;
use crate::game::construction::{ConstructionSite, SiteAction, Structure, SITE_WORK};
use crate::game::equipment::Equipment;
use crate::game::jobs::{can_take_job, JobAssignment, JobKind};
use crate::game::test_support::*;
use crate::game::world::{PersistId, PlayerCommand, Position};
use crate::game::GameEngine;

/// A crew member at `(x, y)` with `levels`.
fn worker(engine: &mut GameEngine, (x, y): (u16, u16), levels: [u8; SKILL_COUNT]) -> Entity {
    spawn_crew_at(engine, x, y);
    let who = crew_entity_at(engine, x, y).unwrap();
    engine
        .ecs
        .entity_mut(who)
        .insert((Equipment::default(), Skills(levels)));
    who
}

/// A site for `action` at `(x, y)`, nothing done yet.
fn site(engine: &mut GameEngine, (x, y): (u16, u16), action: SiteAction) -> JobKind {
    let at = Position::primary(x, y);
    let site = ConstructionSite {
        action,
        progress: 0,
    };
    let e = engine.spawn_with_id((at, site));
    let id = engine.ecs.get::<PersistId>(e).unwrap().0;
    JobKind::WorkSite { site: id, at }
}

fn job(engine: &GameEngine, who: Entity) -> Option<JobKind> {
    engine.ecs.get::<JobAssignment>(who).map(|a| a.job)
}

#[test]
fn the_demo_s_people_start_with_their_role_s_levels() {
    let engine = GameEngine::new_demo_scene();
    let found: Vec<[u8; SKILL_COUNT]> = crate::game::read::with::<Skills>(&engine.ecs)
        .map(|(_, s)| s.0)
        .collect();
    let defs = engine.defs();
    let engineer = defs.skills.starting(Who::Crew, Some(CrewRole::Engineer));
    assert_eq!(engineer, [4, 3, 1, 1, 1]);
    let quartermaster = defs
        .skills
        .starting(Who::Crew, Some(CrewRole::Quartermaster));
    assert_eq!(quartermaster, [1, 2, 1, 2, 4]);
    assert_eq!(found.iter().filter(|&&s| s == engineer).count(), 2);
    assert_eq!(found.iter().filter(|&&s| s == quartermaster).count(), 2);
    let player = engine.player().unwrap();
    let mine = engine.ecs.get::<Skills>(player).unwrap().0;
    assert_eq!(mine, defs.skills.starting(Who::Player, None));
}

#[test]
fn the_closer_one_below_the_least_level_is_passed_over() {
    let mut engine = engine_with_test_room();
    engine.release_player();
    // Machines want Engineering 2: the near one has 1, the far one 4.
    let near = worker(&mut engine, (5, 3), [1, 1, 1, 1, 0]);
    let far = worker(&mut engine, (8, 8), [4, 1, 1, 1, 0]);
    let machine = site(&mut engine, (5, 4), SiteAction::Build(Structure::Machine));
    assert!(!can_take_job(&engine.ecs, engine.grids(), near, &machine));
    assert!(can_take_job(&engine.ecs, engine.grids(), far, &machine));
    engine.tick();
    assert_eq!(job(&engine, near), None);
    assert_eq!(job(&engine, far), Some(machine));
}

#[test]
fn of_two_as_close_the_more_skilled_goes() {
    let mut engine = engine_with_test_room();
    engine.release_player();
    // Both two steps from the wall's site; the second-made is better.
    let worse = worker(&mut engine, (3, 2), [1, 1, 1, 1, 0]);
    let better = worker(&mut engine, (7, 2), [1, 5, 1, 1, 0]);
    let wall = site(&mut engine, (5, 2), SiteAction::Build(Structure::Wall));
    engine.tick();
    assert_eq!(job(&engine, better), Some(wall));
    assert_eq!(job(&engine, worse), None);
}

#[test]
fn the_possessed_work_two_to_three_times_a_plain_worker() {
    for level in [0, 4, MAX_SKILL] {
        let mut engine = engine_with_test_room();
        let player = engine.player().unwrap();
        engine
            .ecs
            .entity_mut(player)
            .insert(Skills([0, level, 0, 0, 0]));
        crate::game::test_support::give(&mut engine, player, 4, 1);
        let action = SiteAction::Build(Structure::Wall);
        engine.enqueue(PlayerCommand::PlaceSite { action });
        engine.tick();
        let done = site_progress(&mut engine, 5, 6).unwrap();
        let plain = crate::game::construction::WORK_PER_TICK;
        assert!(
            (2 * plain..=3 * plain).contains(&done),
            "level {level}: {done}"
        );
        assert_eq!(u32::from(done), rate(&engine.ecs, player, Work::Build));
    }
    // Left to themselves, the same person goes at their own rate.
    let mut engine = engine_with_test_room();
    let player = engine.player().unwrap();
    engine
        .ecs
        .entity_mut(player)
        .insert(Skills([0, 4, 0, 0, 0]));
    let possessed = rate(&engine.ecs, player, Work::Build);
    engine.release_player();
    let own = rate(&engine.ecs, player, Work::Build);
    assert_eq!((possessed, own), (240, 120));
}

#[test]
fn the_failure_roll_is_the_same_from_the_same_seed() {
    let mut engine = engine_with_test_room();
    let who = worker(&mut engine, (2, 2), [0, 0, 0, 0, 0]);
    let rolls = |engine: &mut GameEngine| -> Vec<bool> {
        engine.ecs.insert_resource(SimRng::new(42));
        (0..200)
            .map(|_| fails(&mut engine.ecs, who, Work::Machines))
            .collect()
    };
    let first = rolls(&mut engine);
    assert_eq!(rolls(&mut engine), first);
    // 15% at level 0: some fail, most don't.
    let failed = first.iter().filter(|&&f| f).count();
    assert!((10..=60).contains(&failed), "{failed} of 200");
    // Work that never fails draws nothing.
    let before = engine.ecs.resource::<SimRng>().state();
    assert!(!fails(&mut engine.ecs, who, Work::Deconstruct));
    assert_eq!(engine.ecs.resource::<SimRng>().state(), before);
}

#[test]
fn a_failed_finish_loses_half_the_work_and_says_so() {
    let mut engine = engine_with_test_room();
    let player = engine.player().unwrap();
    let certain = crate::game::defs::Scale {
        base: 1000,
        per_level: 0,
    };
    {
        let mut defs = engine.ecs.resource_mut::<Defs>();
        let work = defs.skills.work.iter_mut().find(|w| w.work == Work::Build);
        work.unwrap().fail_permille = certain;
    }
    crate::game::test_support::give(&mut engine, player, 4, 1);
    let action = SiteAction::Build(Structure::Wall);
    engine.enqueue(PlayerCommand::PlaceSite { action });
    for _ in 0..30 {
        engine.tick();
        if engine.take_notice().is_some() {
            assert_eq!(site_progress(&mut engine, 5, 6), Some(SITE_WORK / 2));
            assert_eq!(sites_at(&mut engine, 5, 6), 1, "not built");
            return;
        }
    }
    panic!("never failed");
}

#[test]
fn a_better_shot_aims_closer() {
    let mut engine = engine_with_test_room();
    let poor = worker(&mut engine, (2, 2), [0, 0, 0, 0, 0]);
    let good = worker(&mut engine, (3, 2), [0, 0, 0, 8, 0]);
    let base = engine.defs().handling.ai.aim_error;
    let error = |who| crate::game::ai::shoot::aim_error(&engine.ecs, who);
    assert!(error(poor) > base && error(good) < base);
    // Raiders start at Combat 3: the table's own error.
    let raider = engine.defs().skills.starting(Who::Hostile, None);
    assert_eq!(
        engine.defs().skills.work(Work::Shooting).rate.at(raider[3]),
        100
    );
}

#[test]
fn a_save_keeps_everyone_s_skills() {
    let mut engine = GameEngine::new_demo_scene();
    let player = engine.player().unwrap();
    engine
        .ecs
        .entity_mut(player)
        .insert(Skills([9, 8, 7, 6, 0]));
    let loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    let theirs = loaded
        .player()
        .and_then(|p| loaded.ecs.get::<Skills>(p).copied());
    assert_eq!(theirs, Some(Skills([9, 8, 7, 6, 0])));
    let before = engine.canonical_hash();
    engine
        .ecs
        .entity_mut(player)
        .insert(Skills([9, 8, 7, 5, 0]));
    assert_ne!(engine.canonical_hash(), before, "skills are in the hash");
}
