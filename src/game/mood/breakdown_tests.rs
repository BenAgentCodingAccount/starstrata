use super::breakdown::{break_down, is_broken};
use super::*;
use crate::game::defs::BreakKind;
use crate::game::jobs::JobAssignment;
use crate::game::pawn_orders::PawnOrder;
use crate::game::test_support::*;
use crate::game::view::{AlertKind, MoodState};
use crate::game::world::PlayerCommand;

fn seconds(engine: &mut GameEngine, n: u32) {
    for _ in 0..n * 10 {
        engine.tick();
    }
}

/// The demo a second in, the possessed and somebody else of the crew.
fn scene() -> (GameEngine, Entity, Entity) {
    let mut engine = GameEngine::new_demo_scene();
    seconds(&mut engine, 1);
    let me = engine.player().unwrap();
    let all = engine.roster();
    let other = all.iter().find(|r| r.who != me).unwrap().who;
    (engine, me, other)
}

/// `who` stays at mood 0, whatever they think.
fn wretched(engine: &mut GameEngine, who: Entity) {
    let mut mood = engine.ecs.get_mut::<Mood>(who).unwrap();
    mood.level = 0;
    mood.memories = vec![(Cause::CrewmateDied, 90_000); 6];
}

fn id(engine: &GameEngine, who: Entity) -> u64 {
    engine.ecs.get::<PersistId>(who).unwrap().0
}

fn has(engine: &GameEngine, kind: AlertKind) -> bool {
    engine.alerts().iter().any(|a| a.kind == kind)
}

#[test]
fn the_wretched_are_warned_of_and_then_break() {
    let (mut engine, _, who) = scene();
    wretched(&mut engine, who);
    let warn = engine.defs().mood.breakdown.warn_secs;
    seconds(&mut engine, warn - 1);
    assert!(!is_broken(&engine.ecs, who), "not without a warning");
    assert!(has(&engine, AlertKind::NearBreakdown));
    let near = engine.mood_sheet(id(&engine, who)).unwrap().state;
    assert!(matches!(near, MoodState::Near { .. }));
    let mut waited = 0;
    while !is_broken(&engine.ecs, who) {
        seconds(&mut engine, 1);
        waited += 1;
        assert!(waited < 3000);
    }
    assert!(has(&engine, AlertKind::Breakdown));
    assert!(!has(&engine, AlertKind::NearBreakdown));
}

#[test]
fn nobody_breaks_while_possessed() {
    let (mut engine, me, _) = scene();
    wretched(&mut engine, me);
    engine
        .ecs
        .resource_mut::<Defs>()
        .mood
        .breakdown
        .risk_permille = 1000;
    seconds(&mut engine, 90);
    assert!(breakdown::breakdown(&engine.ecs, me).is_none());
    engine.release_player();
    seconds(&mut engine, 2);
    assert!(is_broken(&engine.ecs, me), "once let go they may");
    engine.set_player(me);
    assert!(!is_broken(&engine.ecs, me), "the player has them");
}

#[test]
fn the_broken_take_no_orders_or_jobs_and_it_passes() {
    let (mut engine, _, who) = scene();
    let at = *engine.ecs.get::<Position>(who).unwrap();
    assert!(engine.order(who, PawnOrder::Hold(at)));
    break_down(&mut engine.ecs, who, BreakKind::Refuse);
    assert!(engine
        .ecs
        .get::<crate::game::pawn_orders::OrderQueue>(who)
        .is_none());
    assert!(!engine.order(who, PawnOrder::Hold(at)));
    for _ in 0..300 {
        engine.tick();
        assert!(engine.ecs.get::<JobAssignment>(who).is_none());
    }
    let mut mood = engine.ecs.get_mut::<Mood>(who).unwrap();
    mood.broken.as_mut().unwrap().left = 1;
    seconds(&mut engine, 1);
    assert!(!is_broken(&engine.ecs, who));
    let felt = &engine.ecs.get::<Mood>(who).unwrap().memories;
    assert!(felt.iter().any(|m| m.0 == Cause::LetOut));
    assert!(engine.order(who, PawnOrder::Hold(at)));
}

#[test]
fn a_binge_eats_though_full() {
    let (mut engine, _, who) = scene();
    let food = |engine: &GameEngine| -> u32 {
        let rows = engine.resources().into_iter().flat_map(|c| c.rows);
        let is_food = |k| engine.defs().item(k).is_some_and(|d| d.food.is_some());
        rows.filter(|r| is_food(r.item))
            .map(|r| r.owned.total)
            .sum()
    };
    let before = food(&engine);
    break_down(&mut engine.ecs, who, BreakKind::Binge);
    engine.ecs.get_mut::<Body>(who).unwrap().hunger = 0;
    seconds(&mut engine, 60);
    assert!(food(&engine) + 2 <= before, "{} of {before}", food(&engine));
}

#[test]
fn someone_smashing_things_breaks_furniture_never_the_hull() {
    let (mut engine, _, who) = scene();
    let smashes = engine.defs().mood.breakdown.smashes.clone();
    assert!(!smashes.contains(&TileKind::Wall) && !smashes.contains(&TileKind::Window));
    break_down(&mut engine.ecs, who, BreakKind::Smash);
    let tiles = |engine: &GameEngine| -> Vec<TileKind> {
        let grid = engine.grids().iter().next().unwrap();
        let mut all = Vec::new();
        for (_, level) in grid.levels.iter() {
            let map = &level.tile_map;
            for y in 0..map.height() {
                all.extend((0..map.width()).filter_map(|x| map.tile(x, y)));
            }
        }
        all
    };
    let before = tiles(&engine);
    engine
        .ecs
        .get_mut::<Mood>(who)
        .unwrap()
        .broken
        .as_mut()
        .unwrap()
        .left = 90;
    seconds(&mut engine, 60);
    let after = tiles(&engine);
    let pairs = before.iter().zip(&after);
    let gone: Vec<TileKind> = pairs.filter(|(a, b)| a != b).map(|(a, _)| *a).collect();
    assert!(gone.iter().any(|k| smashes.contains(k)), "{gone:?}");
    assert!(!gone.contains(&TileKind::Wall));
}

#[test]
fn a_possessed_person_talks_them_down_or_has_to_wait() {
    for (odds, works) in [(100, true), (0, false)] {
        let (mut engine, me, who) = scene();
        engine
            .ecs
            .resource_mut::<Defs>()
            .mood
            .breakdown
            .talk_odds_pct = odds;
        break_down(&mut engine.ecs, who, BreakKind::Refuse);
        let at = *engine.ecs.get::<Position>(who).unwrap();
        let rows = engine.jobs_by_hand(at);
        let (label, command) = rows.first().unwrap().clone();
        assert!(label.contains(&format!("{odds}%")), "{label}");
        assert_eq!(
            command,
            PlayerCommand::TalkDown {
                who: id(&engine, who)
            }
        );
        // Too far off, nothing comes of it.
        let far = at.with_xy(at.x.saturating_sub(5), at.y);
        engine.ecs.entity_mut(me).insert(far);
        engine.enqueue(command.clone());
        engine.tick();
        assert_eq!(engine.ecs.get::<Mood>(me).unwrap().talk, None);
        let beside = at.with_xy(at.x - 1, at.y);
        engine.ecs.entity_mut(me).insert((beside, Heading::E));
        assert_eq!(engine.talk_ahead(), Some(command.clone()));
        engine.enqueue(command);
        seconds(&mut engine, 9);
        assert!(is_broken(&engine.ecs, who), "it takes ten seconds");
        seconds(&mut engine, 2);
        assert_eq!(is_broken(&engine.ecs, who), !works);
        let unmoved = engine.ecs.get::<Mood>(who).unwrap().unmoved;
        assert_eq!(unmoved > 50, !works);
        assert!(engine.ecs.get::<Mood>(me).unwrap().talk.is_none());
    }
}
