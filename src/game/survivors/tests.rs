use super::*;
use crate::game::sector::{make_place, SectorId};
use crate::game::test_support::spawn_crew_at;
use crate::game::GameEngine;

/// A game with a beacon made at a site, nobody of the player's there, and the
/// people waiting.
fn beacon() -> (GameEngine, SectorId, Vec<Entity>) {
    let mut engine = GameEngine::new_with_test_room();
    let sites = &engine.sector_map().sites;
    let site = sites.iter().find(|s| s.kind == SiteKind::DistressBeacon);
    let to = site.unwrap().id;
    with_grids(&mut engine.ecs, |world, grids| make_place(world, grids, to));
    let waiting = people(&engine.ecs)
        .filter(|e| allegiance_of(&engine.ecs, e.id()) == GridOwner::Neutral)
        .map(|e| e.id())
        .collect();
    (engine, to, waiting)
}

#[test]
fn they_wait_for_whoever_comes_and_then_are_crew() {
    let (mut engine, to, waiting) = beacon();
    assert!((1..=2).contains(&waiting.len()));
    for _ in 0..50 {
        engine.tick();
    }
    let ours = |e: &GameEngine, who| allegiance_of(&e.ecs, who).is_player();
    assert!(waiting.iter().all(|&who| !ours(&engine, who)));
    spawn_crew_at(&mut engine, 5, 5);
    let finder = crate::game::test_support::crew_entity_at(&mut engine, 5, 5).unwrap();
    let ship = engine.grids().in_sector(to).next().unwrap().id;
    // Inside the door of the cabin.
    let there = Position::new(ship, 1, 3, 0);
    engine.ecs.entity_mut(finder).insert(there);
    engine.tick();
    for &who in &waiting {
        assert!(ours(&engine, who) && engine.ecs.get::<Crew>(who).is_some());
        let routine = engine.ecs.get::<Routine>(who).unwrap();
        let role = engine.ecs.get::<CrewRole>(who).unwrap().0;
        let shift = &engine.defs().routines[usize::from(routine.def_index)];
        assert_eq!(shift.role, role);
        // Hungry and hurt, but on their feet.
        let body = engine.ecs.get::<Body>(who).unwrap();
        assert!(body.damage() > 0 && body.hunger > 1000);
        assert!(!is_downed(&engine.ecs, who));
    }
    assert!(engine.sector_map().get(to).unwrap().cleared);
}

#[test]
fn a_beacon_saves_with_its_people() {
    let (mut engine, _, waiting) = beacon();
    engine.tick();
    let loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    let still = people(&loaded.ecs)
        .filter(|e| allegiance_of(&loaded.ecs, e.id()) == GridOwner::Neutral)
        .count();
    assert_eq!(still, waiting.len());
}
