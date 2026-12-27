//! Tests of having fun: in free hours, in company, by hand.

use super::*;
use crate::game::defs::Cause;
use crate::game::GameEngine;

/// A new game with nobody possessed, at `hour`, its people given an hour's
/// worth of nothing yet.
fn at_hour(hour: u64) -> GameEngine {
    let mut engine = GameEngine::new_game(Defs::builtin().clone(), 1);
    engine.release_player();
    let day = &engine.defs().day;
    let (ticks, from) = (u64::from(day.hour_ticks), u64::from(day.starts_at));
    engine.ecs.resource_mut::<TickCount>().0 = (hour + 24 - from) % 24 * ticks;
    ticks_on(&mut engine, 10);
    engine
}

fn ticks_on(engine: &mut GameEngine, n: u32) {
    for _ in 0..n {
        engine.tick();
    }
}

fn first(engine: &GameEngine) -> Entity {
    engine.roster()[0].who
}

fn fun(engine: &GameEngine, who: Entity) -> Fun {
    engine.ecs.get::<Fun>(who).unwrap().clone()
}

fn games(engine: &GameEngine, kind: TileKind) -> Vec<Position> {
    tiles_of_ours(engine.grids(), &[kind])
}

/// Take every tile of `kind` away.
fn without(engine: &mut GameEngine, kind: TileKind) {
    for at in games(engine, kind) {
        let grid = engine.grids_mut().get_mut(at.grid).unwrap();
        let map = &mut grid.levels.get_mut(at.z).unwrap().tile_map;
        map.set_tile(at.x, at.y, TileKind::Floor).unwrap();
    }
}

/// `who` stands where `at` is used from.
fn beside(engine: &mut GameEngine, who: Entity, at: Position) {
    let (spot, _) = spots(&engine.ecs, engine.grids(), at)[0];
    engine.ecs.entity_mut(who).insert((spot, Path(Vec::new())));
}

#[test]
fn off_shift_they_go_and_play_and_it_does_them_good() {
    // The day shift's evening off.
    let mut engine = at_hour(18);
    let who = first(&engine);
    let before = fun(&engine, who).level;
    ticks_on(&mut engine, 500);
    let after = fun(&engine, who);
    assert!(after.level > before + 5 * FULL / 100, "{before} {after:?}");
    // Both who are off fancy the same at this hour.
    let (what, at) = doing(&engine.ecs, engine.grids(), who).expect("at it");
    assert_eq!(what, Pastime::Cards);
    assert!(has_company(&engine.ecs, who, at, what));
    // The evening shift is at work.
    let worker = engine.roster()[1].who;
    assert_eq!(fun(&engine, worker).at, None);
}

#[test]
fn a_cabinet_is_for_one_and_needs_power() {
    // Both who are off fancy the arcade at this hour.
    let mut engine = at_hour(19);
    let at = games(&engine, TileKind::Arcade)[0];
    assert_eq!(
        pastime(&engine.ecs, engine.grids(), at),
        Some(Pastime::Arcade)
    );
    ticks_on(&mut engine, 500);
    let mut taken: Vec<Position> = engine
        .roster()
        .iter()
        .filter_map(|r| fun(&engine, r.who).at)
        .filter(|&at| pastime(&engine.ecs, engine.grids(), at) == Some(Pastime::Arcade))
        .collect();
    let players = taken.len();
    assert_eq!(players, 2);
    taken.dedup();
    assert_eq!(taken.len(), players);
    let level = engine.grids_mut().get_mut(at.grid).unwrap();
    level.levels.get_mut(at.z).unwrap().power.powered.clear();
    assert_eq!(pastime(&engine.ecs, engine.grids(), at), None);
}

#[test]
fn with_only_tables_they_sit_together() {
    let mut engine = at_hour(18);
    without(&mut engine, TileKind::Arcade);
    without(&mut engine, TileKind::CardTable);
    // Two are off at this hour.
    let off: Vec<Entity> = engine
        .roster()
        .iter()
        .map(|r| r.who)
        .filter(|&who| slot(&engine.ecs, who) == Slot::Free)
        .collect();
    assert_eq!(off.len(), 2);
    ticks_on(&mut engine, 1200);
    for &who in &off {
        let (what, at) = doing(&engine.ecs, engine.grids(), who).expect("they sit");
        assert_eq!(what, Pastime::Sitting);
        assert!(has_company(&engine.ecs, who, at, what));
    }
}

#[test]
fn the_possessed_play_by_hand_and_have_more_of_it() {
    let had = |possessed: bool| {
        let mut engine = at_hour(18);
        let who = first(&engine);
        let at = games(&engine, TileKind::Arcade)[0];
        beside(&mut engine, who, at);
        engine.ecs.get_mut::<Fun>(who).unwrap().level = FULL / 10;
        if possessed {
            engine.set_player(who);
            let rows = engine.jobs_by_hand(at);
            let row = rows.iter().find(|(_, c)| *c == PlayerCommand::Play { at });
            engine.enqueue(row.expect("it is offered").1);
        }
        ticks_on(&mut engine, 100);
        assert!(fun(&engine, who).at.is_some());
        fun(&engine, who).level - FULL / 10
    };
    let (crew, own) = (had(false), had(true));
    assert!(own >= crew * 3 / 2, "{own} against {crew}");
}

#[test]
fn walking_off_ends_it() {
    let mut engine = at_hour(18);
    let who = first(&engine);
    let at = games(&engine, TileKind::CardTable)[0];
    beside(&mut engine, who, at);
    engine.set_player(who);
    engine.enqueue(PlayerCommand::Play { at });
    ticks_on(&mut engine, 12);
    assert_eq!(fun(&engine, who).at, Some(at));
    let far = games(&engine, TileKind::Arcade)[0];
    beside(&mut engine, who, far);
    ticks_on(&mut engine, 12);
    assert_eq!(fun(&engine, who).at, None);
}

#[test]
fn bored_people_mind_it_and_a_meal_helps_a_little() {
    let mut engine = at_hour(10);
    let who = first(&engine);
    let id = engine.roster()[0].id;
    let minds = |engine: &GameEngine| {
        let words = &engine.defs().mood.thought(Cause::Bored).words;
        let sheet = engine.mood_sheet(id).unwrap();
        sheet.thoughts.iter().any(|t| t.words == *words)
    };
    assert!(!minds(&engine));
    engine.ecs.get_mut::<Fun>(who).unwrap().level = 0;
    ticks_on(&mut engine, 20);
    assert!(minds(&engine));
    let food = engine.defs().items.iter().find_map(|i| i.food.clone());
    crate::game::mood::ate(&mut engine.ecs, who, &food.expect("some food"));
    assert!(fun(&engine, who).pct() >= 5);
}
