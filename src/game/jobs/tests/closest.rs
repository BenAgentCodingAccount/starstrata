//! Who gets a job: the shortcuts that spare a search for a path pick the
//! same person as looking at everyone does.

use super::*;
use crate::game::demo_scene::{SHUTTLE_PORT, STATION_PORT};
use crate::game::grid::GridId;
use crate::game::jobs::dispatch::{best_for, Regions};
use crate::game::pathfinding::walkable_from;
use crate::game::pawn_orders::least_steps;
use crate::game::read;
use crate::game::world::{CrewRole, TileState};

/// The one to take `job` as the rule says it, everyone's way worked out.
fn by_the_rule(engine: &GameEngine, free: &[Entity], job: &JobKind) -> Option<usize> {
    let (world, grids) = (&engine.ecs, engine.grids());
    let work = job_work(world, job);
    let ranked = free.iter().enumerate().filter_map(|(i, &who)| {
        let skill = work.map_or(0, |w| skills::work_level(world, who, w));
        let cost = job_cost(world, grids, who, job)?;
        Some((cost, std::cmp::Reverse(skill), i))
    });
    ranked.min().map(|(.., i)| i)
}

/// The demo with nobody possessed, some way into its routines.
fn demo() -> GameEngine {
    let mut engine = GameEngine::new_demo_scene();
    engine.release_player();
    for _ in 0..40 {
        engine.tick();
    }
    engine
}

/// Every `step`th built tile of every grid and level, walkable or not.
fn places(engine: &GameEngine, step: usize) -> Vec<Position> {
    let mut built = Vec::new();
    for grid in engine.grids().iter() {
        for (z, level) in grid.levels.iter() {
            let map = &level.tile_map;
            for (x, y) in (0..map.height()).flat_map(|y| (0..map.width()).map(move |x| (x, y))) {
                if !matches!(map.tile(x, y), Some(TileKind::Space | TileKind::Open)) {
                    built.push(Position::new(grid.id, x, y, z));
                }
            }
        }
    }
    built.into_iter().step_by(step).collect()
}

#[test]
fn the_one_picked_is_the_one_the_rule_says_wherever_the_job_is() {
    let mut engine = demo();
    let mut free: Vec<(u64, Entity)> = read::with::<CrewRole>(&engine.ecs)
        .map(|(e, _)| (e.get::<PersistId>().unwrap().0, e.id()))
        .collect();
    free.sort_unstable();
    let free: Vec<Entity> = free.into_iter().map(|(_, e)| e).collect();
    for &who in &free {
        abort(&mut engine.ecs, who);
    }
    let mut picked = std::collections::BTreeSet::new();
    let mut nobody = 0;
    // Kept from one job to the next, as the dispatcher does.
    let mut known = Regions::default();
    for at in places(&engine, 97) {
        let console = JobKind::ManSensors { console: at };
        let best = best_for(&engine.ecs, engine.grids(), &free, &console, &mut known);
        assert_eq!(best, by_the_rule(&engine, &free, &console), "{at:?}");
        nobody += usize::from(best.is_none());
        picked.extend(best);
    }
    assert!(picked.len() > 2, "more than one of them: {picked:?}");
    assert!(nobody > 0, "somewhere nobody can get to");
}

#[test]
fn no_way_is_shorter_than_the_least_steps() {
    let mut engine = demo();
    // The shuttle is docked: open the way through.
    for (grid, (x, y)) in [(GridId::PRIMARY, STATION_PORT), (GridId(1), SHUTTLE_PORT)] {
        let grid = engine.grids_mut().get_mut(grid).unwrap();
        let map = &mut grid.level_mut(0).unwrap().tile_map;
        map.set_state(x, y, TileState::Airlock { sealed: false })
            .unwrap();
    }
    let (defs, grids) = (engine.defs(), engine.grids());
    let mut from = places(&engine, 211);
    let aboard = |p: &Position| p.grid == GridId(1);
    from.extend(places(&engine, 7).into_iter().filter(aboard));
    let (mut ways, mut across) = (0, 0);
    for &a in &from {
        for &b in from.iter().step_by(3) {
            let Some(steps) = steps_to(defs, grids, a, b, false) else {
                continue;
            };
            ways += 1;
            across += usize::from(a.grid != b.grid);
            let least = least_steps(defs, grids, a, b).expect("joined");
            assert!(least <= steps, "{a:?} to {b:?}: {steps} steps, not {least}");
        }
    }
    assert!(ways > 50, "{ways}");
    assert!(across > 0, "some through a dock");
}

#[test]
fn nobody_walks_where_someone_in_the_same_place_cannot() {
    let (mut engine, who) = room();
    let other = worker(&mut engine, 2, 3);
    // A closed cell with the job in it.
    let map = &mut engine.base_level_mut().tile_map;
    for (x, y) in [
        (6, 5),
        (6, 6),
        (6, 7),
        (7, 5),
        (8, 5),
        (8, 6),
        (8, 7),
        (7, 7),
    ] {
        map.set_tile(x, y, TileKind::Wall).unwrap();
    }
    let (defs, grids) = (engine.defs(), engine.grids());
    let here = Position::primary(2, 2);
    let places = walkable_from(grids, defs, here).unwrap();
    assert!(places.contains(&Position::primary(2, 3)));
    assert!(!places.contains(&Position::primary(7, 6)));
    let job = JobKind::ManSensors {
        console: Position::primary(7, 6),
    };
    let mut known = Regions::default();
    let free = [who, other];
    assert_eq!(best_for(&engine.ecs, grids, &free, &job, &mut known), None);
    // What is known of one job's place does not keep them from another's.
    let job = JobKind::ManSensors {
        console: Position::primary(4, 6),
    };
    let best = best_for(&engine.ecs, grids, &free, &job, &mut known);
    assert_eq!(best, by_the_rule(&engine, &free, &job));
    assert!(best.is_some());
}

#[test]
fn the_shortest_way_is_that_of_a_search_to_every_goal() {
    use crate::game::pathfinding::find_path_across;
    use crate::game::pawn_orders::{beside, can_stand, shortest_path};
    let engine = demo();
    let (defs, grids) = (engine.defs(), engine.grids());
    let mut all = places(&engine, 13);
    all.retain(|&p| p.grid == GridId::PRIMARY && can_stand(defs, grids, p));
    let mut found = 0;
    for &from in all.iter().step_by(all.len() / 12) {
        for &to in all.iter().step_by(all.len() / 25) {
            let goals = || beside(to).map(|(p, _)| p);
            let ways = goals().filter_map(|goal| find_path_across(grids, defs, from, goal));
            let want = ways.min_by_key(Vec::len);
            found += usize::from(want.is_some());
            assert_eq!(
                shortest_path(defs, grids, from, goals(), false),
                want,
                "{from:?} to {to:?}"
            );
        }
    }
    assert!(found > 50, "{found}");
}

#[test]
fn air_judged_once_for_the_exposed_is_as_judged_for_each() {
    use crate::game::jobs::{in_hazard, needs_protection};
    use crate::game::medical::hazard::HazardCheck;
    let engine = demo();
    let (world, grids) = (&engine.ecs, engine.grids());
    let exposed: Vec<(Entity, Position)> = read::with::<CrewRole>(world)
        .filter(|(e, _)| HazardCheck::new(world, e.id()).is_unprotected())
        .map(|(e, _)| (e.id(), *e.get::<Position>().unwrap()))
        .collect();
    let (mut bad, mut good) = (0, 0);
    for at in places(&engine, 53) {
        let judged = needs_protection(world, grids, at);
        for &(who, here) in &exposed {
            // Where they stand is fine, so only the job's place counts.
            assert!(!in_hazard(world, grids, who, here, here));
            assert_eq!(in_hazard(world, grids, who, here, at), judged, "{at:?}");
            *if judged { &mut bad } else { &mut good } += 1;
        }
    }
    assert!(bad > 0 && good > 0, "{bad} {good}");
}
