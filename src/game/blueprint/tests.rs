//! Tests of blueprints: placing them, staging their materials, becoming a
//! site, and being cancelled.

use super::*;
use crate::game::construction::Structure;
use crate::game::fabricator::Pick;
use crate::game::test_support::*;
use crate::game::world::PlayerCommand;

const STEEL: u16 = 4;

/// Whether all that nobody brings to `bp` is so many of one kind.
fn nobody_brings(world: &World, bp: Entity, one: (u16, u16)) -> bool {
    let all = unclaimed_missing(world, bp).into_iter();
    all.map(|n| (n.pick.item(), n.count)).eq([one])
}

const CABLE: u16 = 5;

/// Run `f` with the world and the grids apart, as a system would.
fn with<R>(engine: &mut GameEngine, f: impl FnOnce(&mut World, &Grids) -> R) -> R {
    let grids = std::mem::take(engine.grids_mut());
    let out = f(&mut engine.ecs, &grids);
    *engine.grids_mut() = grids;
    out
}

fn place(engine: &mut GameEngine, x: u16, y: u16, action: SiteAction) -> Option<Entity> {
    with(engine, |w, g| {
        place_blueprint(w, g, Position::primary(x, y), action, true)
    })
}

fn lamp() -> SiteAction {
    SiteAction::Build(Structure::Lamp)
}

fn id(engine: &GameEngine, e: Entity) -> u64 {
    engine.ecs.get::<PersistId>(e).unwrap().0
}

/// A stack of `count` of `kind` at `(x, y)` claimed for `bp`, carried by
/// `hauler`.
fn stage(
    engine: &mut GameEngine,
    bp: Entity,
    (kind, count): (u16, u16),
    (x, y): (u16, u16),
    hauler: Option<u64>,
) -> Entity {
    let owner = id(engine, bp);
    let item = engine.defs().new_item(kind, count);
    let item = engine.spawn_with_id((Position::primary(x, y), item));
    assert!(crate::game::reservations::reserve(
        &mut engine.ecs,
        item,
        owner,
        hauler
    ));
    item
}

fn loose(engine: &mut GameEngine, kind: u16, count: u16, (x, y): (u16, u16)) -> Entity {
    let item = engine.defs().new_item(kind, count);
    engine.spawn_with_id((Position::primary(x, y), item))
}

fn count(engine: &GameEngine, item: Entity) -> Option<u16> {
    engine.ecs.get::<Item>(item).map(|i| i.stack_count)
}

fn promote(engine: &mut GameEngine, bp: Entity) -> Option<Entity> {
    with(engine, |w, g| try_promote_blueprint(w, g, bp))
}

#[test]
fn a_blueprint_costs_nothing_and_a_tile_takes_one() {
    let mut engine = engine_with_test_room();
    let player = engine.player().unwrap();
    let bp = place(&mut engine, 3, 3, lamp()).expect("placed with nothing carried");
    let blueprint = engine.ecs.get::<Blueprint>(bp).unwrap();
    let needs = blueprint.needs.iter().map(|n| (n.pick, n.count));
    let plain = [(Pick::Any(STEEL), 1), (Pick::Any(CABLE), 1)];
    assert!(needs.eq(plain));
    assert!(blueprint.auto);
    assert!(engine
        .ecs
        .get::<crate::game::equipment::Equipment>(player)
        .is_some());
    assert_eq!(place(&mut engine, 3, 3, lamp()), None, "a second one");
    let site = ConstructionSite {
        action: lamp(),
        progress: 0,
    };
    engine.spawn_with_id((Position::primary(6, 3), site));
    assert_eq!(place(&mut engine, 6, 3, lamp()), None, "a site is there");
    let unmount = SiteAction::Unmount { side: Heading::S };
    assert_eq!(
        place(&mut engine, 4, 4, unmount),
        None,
        "nothing to take down"
    );
}

#[test]
fn staged_stacks_on_and_beside_it_make_it_a_site_using_only_its_own() {
    let mut engine = engine_with_test_room();
    let a = place(&mut engine, 3, 3, lamp()).unwrap();
    let b = place(&mut engine, 3, 4, lamp()).unwrap();
    // A's steel on its tile, its cable beside it.
    let steel = stage(&mut engine, a, (STEEL, 1), (3, 3), None);
    assert_eq!(missing_materials(&engine.ecs, a), vec![(CABLE, 1)]);
    let cable = stage(&mut engine, a, (CABLE, 1), (2, 3), None);
    // B's stacks lie in A's range, a free stack on A's tile.
    let theirs = stage(&mut engine, b, (CABLE, 1), (3, 4), None);
    let free = loose(&mut engine, STEEL, 2, (3, 3));
    assert_eq!(missing_materials(&engine.ecs, a), vec![]);
    assert_eq!(
        missing_materials(&engine.ecs, b),
        vec![(STEEL, 1)],
        "not A's steel"
    );
    let site = promote(&mut engine, a).expect("everything is there");
    assert_eq!(
        engine.ecs.get::<ConstructionSite>(site).map(|s| s.progress),
        Some(0)
    );
    assert_eq!(
        engine.ecs.get::<Position>(site),
        Some(&Position::primary(3, 3))
    );
    assert!(engine.ecs.get_entity(a).is_none(), "the blueprint is gone");
    assert_eq!((count(&engine, steel), count(&engine, cable)), (None, None));
    assert_eq!(count(&engine, theirs), Some(1), "B's own stays");
    assert_eq!(count(&engine, free), Some(2), "nobody's stays");
}

#[test]
fn not_enough_is_not_a_site_and_too_much_is_freed() {
    let mut engine = engine_with_test_room();
    let bp = place(&mut engine, 3, 3, lamp()).unwrap();
    let steel = stage(&mut engine, bp, (STEEL, 5), (3, 2), None);
    assert_eq!(promote(&mut engine, bp), None, "no cable");
    // Two steps away is not staged.
    let far = stage(&mut engine, bp, (CABLE, 1), (5, 3), None);
    assert_eq!(promote(&mut engine, bp), None, "the cable is too far");
    assert!(engine.ecs.get_entity(far).is_some());
    stage(&mut engine, bp, (CABLE, 1), (3, 3), None);
    assert!(promote(&mut engine, bp).is_some());
    assert_eq!(count(&engine, steel), Some(4), "one used");
    assert!(
        engine.ecs.get::<ReservedFor>(steel).is_none(),
        "the rest freed"
    );
    assert!(engine.ecs.get::<ReservedFor>(far).is_none());
}

#[test]
fn what_is_carried_there_is_on_its_way_not_staged() {
    let mut engine = engine_with_test_room();
    let bp = place(&mut engine, 3, 3, lamp()).unwrap();
    let hauler = Some(id(&engine, engine.player().unwrap()));
    stage(&mut engine, bp, (STEEL, 1), (3, 3), hauler);
    let bp_id = id(&engine, bp);
    assert_eq!(in_transit_counts(&engine.ecs, bp_id), vec![(STEEL, 1)]);
    assert_eq!(
        staged_counts(&engine.ecs, bp_id, Position::primary(3, 3)),
        vec![]
    );
    assert_eq!(
        missing_materials(&engine.ecs, bp),
        vec![(STEEL, 1), (CABLE, 1)]
    );
    assert!(nobody_brings(&engine.ecs, bp, (CABLE, 1)));
}

#[test]
fn a_staged_stack_taken_away_is_missing_again() {
    let mut engine = engine_with_test_room();
    // The player stands at (5, 5); the blueprint is beside them.
    let bp = place(&mut engine, 5, 6, lamp()).unwrap();
    stage(&mut engine, bp, (CABLE, 1), (5, 6), None);
    let steel = stage(&mut engine, bp, (STEEL, 1), (5, 5), None);
    assert_eq!(missing_materials(&engine.ecs, bp), vec![]);
    let item = id(&engine, steel);
    engine.enqueue(PlayerCommand::PickUp { item, count: 1 });
    engine.tick();
    assert!(engine.ecs.get::<Position>(steel).is_none(), "picked up");
    assert_eq!(missing_materials(&engine.ecs, bp), vec![(STEEL, 1)]);
}

#[test]
fn cancelling_frees_its_stacks_where_they_lie() {
    let mut engine = engine_with_test_room();
    let bp = place(&mut engine, 3, 3, lamp()).unwrap();
    let steel = stage(&mut engine, bp, (STEEL, 1), (3, 3), None);
    let cable = stage(&mut engine, bp, (CABLE, 1), (7, 7), Some(1));
    cancel_blueprint(&mut engine.ecs, bp);
    assert!(engine.ecs.get_entity(bp).is_none());
    for item in [steel, cable] {
        assert!(engine.ecs.get::<ReservedFor>(item).is_none());
        assert!(engine.ecs.get::<Position>(item).is_some(), "still there");
    }
}

#[test]
fn a_wall_waits_for_its_tile_to_clear() {
    let mut engine = engine_with_test_room();
    let wall = SiteAction::Build(Structure::Wall);
    let bp = place(&mut engine, 3, 3, wall).unwrap();
    let required = missing_materials(&engine.ecs, bp);
    for &(kind, n) in &required {
        stage(&mut engine, bp, (kind, n), (3, 3), None);
    }
    spawn_crew_at(&mut engine, 3, 3);
    assert_eq!(promote(&mut engine, bp), None, "someone stands there");
    let crew = crew_entity_at(&mut engine, 3, 3).unwrap();
    engine.ecs.entity_mut(crew).insert(Position::primary(6, 6));
    assert!(promote(&mut engine, bp).is_some());
}

#[test]
fn a_site_takes_the_place_of_a_blueprint_for_the_same_job_only() {
    let mut engine = engine_with_test_room();
    let player = engine.player().unwrap();
    give(&mut engine, player, STEEL, 5);
    // The player faces (5, 6).
    give(&mut engine, player, CABLE, 5);
    // Part of what the lamp needs is there, so nobody starts it yet.
    let bp = place(&mut engine, 5, 6, lamp()).unwrap();
    stage(&mut engine, bp, (STEEL, 1), (5, 6), None);
    engine.enqueue(PlayerCommand::PlaceSite {
        action: SiteAction::Build(Structure::Table),
    });
    engine.tick();
    assert_eq!(sites_at(&mut engine, 5, 6), 0);
    assert_eq!(held(&engine, player, STEEL), 5, "nothing taken");
    // The planned job itself, paid for by whoever does it.
    engine.enqueue(PlayerCommand::PlaceSite { action: lamp() });
    engine.tick();
    assert_eq!(sites_at(&mut engine, 5, 6), 1);
    assert!(engine.ecs.get_entity(bp).is_none(), "the blueprint is gone");
    assert!(held(&engine, player, STEEL) < 5, "paid");
    let claims = crate::game::read::with::<ReservedFor>(&engine.ecs).count();
    assert_eq!(claims, 0, "what was staged is free again");
}

#[test]
fn blueprints_and_their_claims_are_saved() {
    let mut engine = engine_with_test_room();
    let bp = place(&mut engine, 3, 3, lamp()).unwrap();
    stage(&mut engine, bp, (STEEL, 1), (3, 3), None);
    let state = engine.sim_state();
    let loaded = GameEngine::from_sim_state(&state).expect("loads");
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    let views = loaded.blueprints_on(GridId::PRIMARY, 0);
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].at, Position::primary(3, 3));
    assert_eq!(views[0].action, lamp());
    assert_eq!(views[0].missing, vec![(CABLE, 1)]);
}
