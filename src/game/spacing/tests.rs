//! Tests of spacing: who goes, who stays, crowds, hazards, walking past
//! and round one another, and orders to a taken tile.

use super::*;
use crate::game::ai::raiders::{spawn_raider, RAIDER_FACTION};
use crate::game::atmosphere::Atmosphere;
use crate::game::medical::{BloodType, Body, Lying};
use crate::game::pawn_orders::PawnOrder;
use crate::game::test_support::*;
use crate::game::world::{TileKind, TileMap};
use crate::game::GameEngine;

/// A 20 by 9 room of floor with good air, walled round.
fn room() -> GameEngine {
    let mut map = TileMap::filled(20, 9, TileKind::Floor);
    for x in 0..20 {
        map.set_tile(x, 0, TileKind::Wall).unwrap();
        map.set_tile(x, 8, TileKind::Wall).unwrap();
    }
    for y in 0..9 {
        map.set_tile(0, y, TileKind::Wall).unwrap();
        map.set_tile(19, y, TileKind::Wall).unwrap();
    }
    let mut engine = GameEngine::new(map);
    let level = engine.base_level_mut();
    level.atmos = Atmosphere::new_filled(&level.tile_map);
    engine
}

/// One of the player's crew at `(x, y)`, with a body.
fn crew(engine: &mut GameEngine, x: u16, y: u16) -> Entity {
    spawn_crew_at(engine, x, y);
    let mut found: Vec<(u64, Entity)> = people(&engine.ecs)
        .filter(|e| !e.contains::<Body>())
        .map(|e| (e.get::<PersistId>().unwrap().0, e.id()))
        .collect();
    found.sort_unstable();
    let who = found.pop().unwrap().1;
    engine
        .ecs
        .entity_mut(who)
        .insert(Body::whole(BloodType::default()));
    who
}

fn at(engine: &GameEngine, who: Entity) -> Position {
    *engine.ecs.get::<Position>(who).unwrap()
}

fn walk(engine: &mut GameEngine, who: Entity, way: &[(u16, u16)]) {
    let way = way.iter().map(|&(x, y)| Position::primary(x, y)).collect();
    engine.ecs.entity_mut(who).insert(Path(way));
}

/// The most people on their feet on one tile now.
fn most(engine: &GameEngine) -> usize {
    let all = standing(&engine.ecs);
    all.iter()
        .map(|a| all.iter().filter(|b| a.at == b.at).count())
        .max()
        .unwrap_or(0)
}

#[test]
fn of_two_on_a_tile_one_steps_off_at_once() {
    let mut engine = room();
    let first = crew(&mut engine, 5, 4);
    let second = crew(&mut engine, 5, 4);
    engine.tick();
    assert_eq!(at(&engine, first), Position::primary(5, 4), "one stays");
    assert_ne!(at(&engine, second), Position::primary(5, 4), "one goes");
    let there = at(&engine, second);
    for _ in 0..20 {
        engine.tick();
    }
    assert_eq!(at(&engine, second), there, "and is content there");
}

#[test]
fn a_crowd_spreads_out_to_a_tile_each() {
    let mut engine = room();
    for _ in 0..8 {
        crew(&mut engine, 5, 4);
    }
    for _ in 0..30 {
        engine.tick();
    }
    assert_eq!(most(&engine), 1);
}

#[test]
fn the_possessed_stay_and_the_other_makes_room() {
    let mut engine = room();
    let other = crew(&mut engine, 5, 4);
    let me = crew(&mut engine, 5, 4);
    engine.set_player(me);
    engine.tick();
    assert_eq!(at(&engine, me), Position::primary(5, 4));
    assert_ne!(at(&engine, other), Position::primary(5, 4));
}

#[test]
fn the_lying_take_up_no_room() {
    let mut engine = room();
    let down = crew(&mut engine, 5, 4);
    engine.ecs.entity_mut(down).insert(Lying);
    let up = crew(&mut engine, 5, 4);
    for _ in 0..5 {
        engine.tick();
    }
    assert_eq!(at(&engine, up), Position::primary(5, 4));
}

#[test]
fn an_enemy_in_sight_comes_first_for_two_but_not_for_three() {
    for (count, spread) in [(2, false), (3, true)] {
        let mut engine = room();
        for _ in 0..count {
            let raider = spawn_raider(&mut engine.ecs, Position::primary(5, 4), RAIDER_FACTION);
            // Nothing to shoot with: a step aside for a clear shot is not
            // what moves them.
            engine
                .ecs
                .entity_mut(raider)
                .insert(crate::game::equipment::Equipment::default());
        }
        let foe = crew(&mut engine, 12, 4);
        engine.set_player(foe);
        with_marks(&mut engine);
        let marked = crate::game::read::with::<MakingRoom>(&engine.ecs).count();
        assert_eq!(marked > 0, spread, "{count} on a tile");
    }
}

/// Run the combat AI and spacing alone, so their marks can be read.
fn with_marks(engine: &mut GameEngine) {
    crate::game::ai::combat_system(&mut engine.ecs);
    // Not walking off to close in: they stand and fight.
    let who: Vec<Entity> = people(&engine.ecs)
        .filter(|e| e.contains::<Path>())
        .map(|e| e.id())
        .collect();
    for who in who {
        engine.ecs.entity_mut(who).insert(Path(Vec::new()));
    }
    spacing_system(&mut engine.ecs);
}

#[test]
fn a_walker_stops_beside_someone_at_the_end_of_their_way_and_goes_round_others() {
    let mut engine = room();
    let still = crew(&mut engine, 8, 4);
    let walker = crew(&mut engine, 5, 4);
    walk(&mut engine, walker, &[(6, 4), (7, 4), (8, 4)]);
    for _ in 0..30 {
        engine.tick();
        assert_eq!(most(&engine), 1, "never the same tile");
    }
    assert_eq!(at(&engine, still), Position::primary(8, 4));

    let mut engine = room();
    crew(&mut engine, 8, 4);
    let walker = crew(&mut engine, 5, 4);
    let way: Vec<(u16, u16)> = (6..=12).map(|x| (x, 4)).collect();
    walk(&mut engine, walker, &way);
    for _ in 0..60 {
        engine.tick();
        assert_eq!(most(&engine), 1, "round them, not through");
    }
    assert_eq!(at(&engine, walker), Position::primary(12, 4));
}

#[test]
fn in_a_corridor_they_still_get_past() {
    let mut engine = room();
    let map = &mut engine.base_level_mut().tile_map;
    for x in 6..12 {
        for y in (1..8).filter(|&y| y != 4) {
            map.set_tile(x, y, TileKind::Wall).unwrap();
        }
    }
    crew(&mut engine, 8, 4);
    let walker = crew(&mut engine, 5, 4);
    let way: Vec<(u16, u16)> = (6..=14).map(|x| (x, 4)).collect();
    walk(&mut engine, walker, &way);
    for _ in 0..80 {
        engine.tick();
    }
    assert_eq!(at(&engine, walker), Position::primary(14, 4));
}

#[test]
fn two_walking_as_one_draw_apart() {
    let mut engine = room();
    let a = crew(&mut engine, 2, 4);
    let b = crew(&mut engine, 2, 4);
    let way: Vec<(u16, u16)> = (3..=16).map(|x| (x, 4)).collect();
    walk(&mut engine, a, &way);
    walk(&mut engine, b, &way);
    for _ in 0..6 {
        engine.tick();
    }
    assert_ne!(at(&engine, a), at(&engine, b));
    for _ in 0..80 {
        engine.tick();
    }
    assert_eq!(most(&engine), 1);
}

#[test]
fn an_order_to_a_taken_tile_ends_beside_it() {
    let mut engine = room();
    let still = crew(&mut engine, 10, 4);
    let sent = crew(&mut engine, 4, 4);
    assert!(engine.order(sent, PawnOrder::Move(Position::primary(10, 4))));
    for _ in 0..80 {
        engine.tick();
        assert_eq!(most(&engine), 1);
    }
    assert!(engine.ecs.get::<OrderQueue>(sent).is_none(), "it is over");
    assert_eq!(at(&engine, still), Position::primary(10, 4));
    let away = at(&engine, sent).x.abs_diff(10) + at(&engine, sent).y.abs_diff(4);
    assert!((1..=2).contains(&away), "{away} away");
}

/// The demo's crew, at their routines and jobs, hardly share a tile: only
/// in passing. All set out for work at once here, so three may meet in a
/// doorway for the length of a step.
#[test]
fn the_demo_crew_keep_apart() {
    let mut engine = GameEngine::new_demo_scene();
    let (mut shared, mut longest, mut now, mut crowded) = (0, 0, 0, 0);
    for _ in 0..2000 {
        engine.tick();
        let most = most(&engine);
        crowded = if most >= CROWD { crowded + 1 } else { 0 };
        assert!(crowded <= 3, "a crowd stays longer than a step");
        now = if most > 1 { now + 1 } else { 0 };
        shared += u32::from(most > 1);
        longest = longest.max(now);
    }
    eprintln!("shared {shared} of 2000 ticks, {longest} at a stretch");
    assert!(longest <= 12 && shared <= 100);
}

#[test]
fn a_tile_is_taken_alike_with_everyone_looked_up_once() {
    let mut engine = GameEngine::new_demo_scene();
    let mut seen = Vec::new();
    for _ in 0..40 {
        engine.tick();
        let all: Vec<(Entity, Position)> = people(&engine.ecs)
            .filter_map(|e| Some((e.id(), *e.get::<Position>()?)))
            .collect();
        let who = all[0].0;
        let taken = |world: &World| -> Vec<bool> {
            let near = |p: Position| [p, p.with_xy(p.x + 1, p.y)];
            let tiles = all.iter().flat_map(|&(_, p)| near(p));
            tiles.map(|at| is_taken(world, who, at)).collect()
        };
        let each = taken(&engine.ecs);
        while_nobody_moves(&mut engine.ecs, |world| assert_eq!(taken(world), each));
        seen.extend(each);
    }
    assert!(seen.contains(&true) && seen.contains(&false));
}
