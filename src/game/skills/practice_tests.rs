//! Tests of learning by doing: what earns experience, levels gained, the
//! activity log's line, the growing mark, and saves.

use super::*;
use crate::game::activity::{Tone, Topic};
use crate::game::construction::Structure;
use crate::game::test_support::*;
use crate::game::world::PlayerCommand;
use crate::game::GameEngine;

/// The test room, its player with `levels`.
fn learner(levels: [u8; SKILL_COUNT]) -> (GameEngine, Entity) {
    let mut engine = engine_with_test_room();
    let who = engine.player().unwrap();
    engine.ecs.entity_mut(who).insert(Skills(levels));
    (engine, who)
}

fn xp(engine: &GameEngine, who: Entity) -> [u32; SKILL_COUNT] {
    engine.ecs.get::<Practice>(who).map_or([0; 5], |p| p.xp)
}

/// The log's lines about levels.
fn told(engine: &GameEngine) -> Vec<(Tone, String)> {
    let entries = engine.activity().entries.iter();
    entries
        .filter(|e| e.topic == Topic::Skills)
        .map(|e| (e.tone, e.text.clone()))
        .collect()
}

#[test]
fn building_teaches_construction_and_machines_engineering() {
    for (structure, skill) in [
        (Structure::Wall, Skill::Construction),
        (Structure::Scrubber, Skill::Engineering),
    ] {
        let (mut engine, who) = learner([4; 5]);
        plain_work(&mut engine);
        engine.ecs.entity_mut(who).insert(Skills([4; 5]));
        for (item, n) in [(4, 10), (5, 10), (6, 10)] {
            crate::game::test_support::give(&mut engine, who, item, n);
        }
        let action = SiteAction::Build(structure);
        engine.enqueue(PlayerCommand::PlaceSite { action });
        for _ in 0..60 {
            engine.tick();
        }
        let earned = xp(&engine, who);
        assert!(earned[skill.index()] > 20, "{structure:?}: {earned:?}");
        let others: u32 = earned.iter().sum();
        assert_eq!(others, earned[skill.index()], "and nothing else");
    }
}

#[test]
fn each_kind_of_work_earns_what_its_entry_says() {
    let (mut engine, who) = learner([1, 1, 1, 1, 1]);
    for work in Work::ALL {
        let def = engine.defs().skills.work(work).clone();
        let before = xp(&engine, who)[def.skill.index()];
        practise(&mut engine.ecs, who, work, Amount::Tick);
        practise(&mut engine.ecs, who, work, Amount::Done);
        let both = def.practice.tick + def.practice.done;
        // A fabricator's recipes say what making them teaches.
        assert_eq!(both > 0, work != Work::Fabricate, "{work:?}");
        let cost = engine.defs().skills.level_cost(1).unwrap();
        let after = (before + both) % cost;
        assert_eq!(xp(&engine, who)[def.skill.index()], after, "{work:?}");
        engine.ecs.entity_mut(who).insert(Skills([1; SKILL_COUNT]));
    }
}

#[test]
fn a_level_is_gained_at_its_cost_and_told() {
    let (mut engine, who) = learner([2, 2, 2, 2, 1]);
    let defs = engine.defs();
    let cost = defs.skills.level_cost(2).unwrap();
    let each = defs.skills.work(Work::Treat).practice.done;
    let treats = cost.div_ceil(each);
    for n in 1..=treats {
        assert_eq!(level(&engine.ecs, who, Skill::Medicine), 2, "before {n}");
        practise(&mut engine.ecs, who, Work::Treat, Amount::Done);
    }
    assert_eq!(level(&engine.ecs, who, Skill::Medicine), 3);
    let over = treats * each - cost;
    let next = engine.defs().skills.level_cost(3);
    assert_eq!(progress(&engine.ecs, who, Skill::Medicine), (over, next));
    engine.tick();
    let name = engine.full_name(who);
    let line = format!("{name} got better at Medicine: level 2 → 3");
    assert_eq!(told(&engine), [(Tone::Good, line)]);
}

#[test]
fn nobody_learns_past_the_highest_level() {
    let (mut engine, who) = learner([MAX_SKILL - 1; SKILL_COUNT]);
    for _ in 0..200 {
        practise(&mut engine.ecs, who, Work::Refuel, Amount::Done);
    }
    let skill = Skill::Engineering;
    assert_eq!(level(&engine.ecs, who, skill), MAX_SKILL);
    assert_eq!(progress(&engine.ecs, who, skill), (0, None));
    engine.tick();
    assert_eq!(told(&engine).len(), 1);
}

#[test]
fn every_shot_teaches_a_little_and_a_hit_on_an_enemy_more() {
    use crate::game::activity::combat::Shot;
    use crate::game::allegiance::Allegiance;
    use crate::game::grid::GridOwner;
    use crate::game::guns::weapon::Weapon;
    let (mut engine, who) = learner([2, 2, 2, 2, 1]);
    spawn_crew_at(&mut engine, 4, 4);
    let other = crew_entity_at(&mut engine, 4, 4).unwrap();
    engine.tick();
    let combat = |e: &GameEngine| xp(e, who)[Skill::Combat.index()];
    let kind = engine.defs().items.iter().find(|i| i.gun.is_some());
    let kind = kind.unwrap().id;
    let gun = Weapon::Gun(kind);
    let def = gun.shot(engine.defs()).unwrap().clone();
    let shot = Shot {
        weapon: gun,
        shooter: engine.ecs.get::<PersistId>(who).unwrap().0,
        meant: None,
        from: Position::primary(5, 5),
    };
    let part = crate::game::medical::BodyPart::LeftArm;
    let hit = |e: &mut GameEngine| {
        crate::game::guns::flight::strike(&mut e.ecs, &shot, other, part, &def);
    };
    hit(&mut engine);
    assert_eq!(combat(&engine), 0, "a friend is no practice");
    let foe = Allegiance(GridOwner::Faction(3));
    engine.ecs.entity_mut(other).insert(foe);
    hit(&mut engine);
    let practice = engine.defs().skills.work(Work::Shooting).practice;
    assert_eq!(combat(&engine), practice.done);
    assert!(practice.tick > 0 && practice.done > practice.tick);
}

#[test]
fn a_skill_shows_as_growing_for_a_while_only() {
    let (mut engine, who) = learner([2, 2, 2, 2, 1]);
    engine.tick();
    let growing = |e: &GameEngine| -> Vec<bool> {
        let id = e.ecs.get::<PersistId>(who).unwrap().0;
        let sheet = e.skill_sheet(id).unwrap();
        sheet.rows.iter().map(|r| r.growing).collect()
    };
    assert_eq!(growing(&engine), [false; 5]);
    practise(&mut engine.ecs, who, Work::Build, Amount::Tick);
    assert_eq!(growing(&engine), [false, true, false, false, false]);
    let window = engine.defs().skills.growing_ticks;
    for _ in 1..window {
        engine.tick();
    }
    assert!(growing(&engine)[1]);
    engine.tick();
    assert_eq!(growing(&engine), [false; 5]);
}

#[test]
fn experience_and_levels_are_saved() {
    let (mut engine, who) = learner([2, 2, 2, 2, 1]);
    let before = engine.canonical_hash();
    practise(&mut engine.ecs, who, Work::Refuel, Amount::Done);
    assert_ne!(engine.canonical_hash(), before, "and hashed");
    let dir = tempdir().unwrap();
    let path = dir.path().join("learnt.ron");
    save_game(&engine, &path).unwrap();
    let mut loaded = load_game(&path).unwrap();
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    let same = loaded.player().unwrap();
    assert_eq!(xp(&loaded, same), xp(&engine, who));
    // Both go on learning alike.
    for (e, who) in [(&mut engine, who), (&mut loaded, same)] {
        for _ in 0..10 {
            practise(&mut e.ecs, who, Work::Refuel, Amount::Done);
        }
        e.tick();
    }
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    let levels = loaded.ecs.get::<Skills>(same).unwrap();
    assert!(levels.level(Skill::Engineering) > 2);
}
