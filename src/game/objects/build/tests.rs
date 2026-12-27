//! Building a reactor: where it fits, what it takes up while planned, and
//! that crew build it from any side.

use super::*;
use crate::game::blueprint::{place_blueprint, planned};
use crate::game::construction::{Structure, SITE_WORK, WORK_PER_TICK};
use crate::game::pawn_orders::PawnOrder;
use crate::game::test_support::*;
use crate::game::world::PlayerCommand;
use crate::game::GameEngine;

const REACTOR: SiteAction = SiteAction::BuildObject(1);

/// The test room with crew at (2, 2) carrying what a reactor takes, and
/// nobody possessed.
fn room() -> (GameEngine, Entity) {
    let mut engine = engine_with_test_room();
    spawn_crew_at(&mut engine, 2, 2);
    let who = crew_entity_at(&mut engine, 2, 2).unwrap();
    let equipment = crate::game::equipment::Equipment::default();
    engine.ecs.entity_mut(who).insert(equipment);
    let player = engine.player().unwrap();
    let corner = Position::primary(8, 8);
    engine.ecs.entity_mut(player).insert(corner);
    engine.release_player();
    engine.tick();
    (engine, who)
}

fn fits_at(engine: &GameEngine, x: u16, y: u16) -> bool {
    let map = engine.tile_map();
    options(&engine.ecs, map, Position::primary(x, y)).contains(&REACTOR)
}

fn plan(engine: &mut GameEngine, x: u16, y: u16, action: SiteAction) -> Option<Entity> {
    let at = Position::primary(x, y);
    crate::game::schedule::with_grids(&mut engine.ecs, |world, grids| {
        place_blueprint(world, grids, at, action, false)
    })
}

/// A site for a reactor at (5, 6), with `progress` on it.
fn site(engine: &mut GameEngine, progress: u16) -> Entity {
    let site = ConstructionSite {
        action: REACTOR,
        progress,
    };
    crate::game::spawn_with_id(&mut engine.ecs, (Position::primary(5, 6), site))
}

fn reactor_at(engine: &GameEngine, x: u16, y: u16) -> Option<Entity> {
    object_at(&engine.ecs, Position::primary(x, y)).map(|o| o.entity)
}

#[test]
fn it_goes_only_where_its_whole_footprint_is_plain_floor() {
    let (mut engine, _) = room();
    assert!(fits_at(&engine, 5, 6));
    let map = engine.tile_map_mut();
    map.set_tile(6, 5, TileKind::Machine).unwrap();
    assert!(!fits_at(&engine, 5, 6), "its far corner is taken");
    assert!(!fits_at(&engine, 5, 5));
    assert!(fits_at(&engine, 4, 6), "beside the machine");
}

#[test]
fn a_plan_for_one_takes_up_every_tile_of_it() {
    let (mut engine, _) = room();
    let wall = SiteAction::Build(Structure::Wall);
    assert!(plan(&mut engine, 6, 5, wall).is_some());
    assert!(
        plan(&mut engine, 5, 6, REACTOR).is_none(),
        "a wall is planned"
    );
    assert!(plan(&mut engine, 3, 6, REACTOR).is_some());
    for (x, y) in [(3, 6), (4, 6), (3, 5), (4, 5)] {
        assert!(planned(&engine.ecs, Position::primary(x, y)), "({x}, {y})");
        assert!(plan(&mut engine, x, y, wall).is_none());
    }
    assert!(plan(&mut engine, 2, 7, REACTOR).is_none(), "they overlap");
}

#[test]
fn crew_build_it_from_the_far_side_and_it_starts_empty() {
    let (mut engine, who) = room();
    site(&mut engine, 0);
    // Only the far corner can be reached: walls round the rest.
    let map = engine.tile_map_mut();
    for (x, y) in [(4, 6), (4, 5), (5, 7), (6, 7)] {
        map.set_tile(x, y, TileKind::Wall).unwrap();
    }
    let item = crate::game::items::item_of_kind(1, 1);
    let lying = crate::game::spawn_with_id(&mut engine.ecs, (Position::primary(6, 5), item));
    let at = Position::primary(5, 6);
    engine.order(
        who,
        PawnOrder::Build {
            action: REACTOR,
            at,
        },
    );
    for _ in 0..u32::from(SITE_WORK / WORK_PER_TICK) * 8 {
        engine.tick();
    }

    let reactor = reactor_at(&engine, 6, 5).expect("built");
    assert_eq!(engine.ecs.get::<Position>(reactor), Some(&at));
    assert_eq!(
        engine.ecs.get::<ReactorFuel>(reactor),
        Some(&ReactorFuel(0))
    );
    assert!(site_over(&engine.ecs, at).is_none(), "the site is gone");
    let level = engine.view_level();
    assert!(level.blocked_by_object(6, 5));
    let to = engine.ecs.get::<Position>(lying).unwrap();
    assert!(!level.is_blocked(to.x, to.y), "moved off to {to:?}");
}

#[test]
fn it_waits_while_someone_stands_where_it_goes() {
    let (mut engine, who) = room();
    site(&mut engine, SITE_WORK);
    spawn_crew_at(&mut engine, 6, 5);
    let other = crew_entity_at(&mut engine, 6, 5).unwrap();
    engine.ecs.entity_mut(who).insert((
        Position::primary(4, 6),
        Heading::E,
        crate::game::world::WorkingOn(Position::primary(5, 6)),
    ));
    let builds = |engine: &mut GameEngine| {
        crate::game::systems::work_system(&mut engine.ecs);
        reactor_at(engine, 5, 6).is_some()
    };
    assert!(!builds(&mut engine));
    engine.ecs.entity_mut(other).insert(Position::primary(2, 3));
    assert!(builds(&mut engine));
}

#[test]
fn the_possessed_place_and_cancel_one_for_its_cost() {
    let mut engine = engine_with_test_room();
    let player = engine.player().unwrap();
    engine
        .ecs
        .entity_mut(player)
        .insert((Position::primary(4, 6), Heading::E));
    let cost = REACTOR.cost(engine.defs()).into_owned();
    for &(kind, count) in &cost {
        give(&mut engine, player, kind, count);
    }
    let asks = engine.defs().build_asks(REACTOR);
    let components: Vec<u16> = asks.iter().filter(|a| a.part).map(|a| a.of).collect();
    engine.enqueue(PlayerCommand::PlaceSite { action: REACTOR });
    engine.tick();
    let built = |e: &GameEngine| site_over(&e.ecs, Position::primary(6, 5)).is_some();
    assert!(!built(&engine), "it has no components");
    for kind in components {
        give(&mut engine, player, kind, 1);
    }
    engine.enqueue(PlayerCommand::PlaceSite { action: REACTOR });
    engine.tick();
    assert!(built(&engine));
    assert_eq!(held(&engine, player, cost[0].0), 0);
    engine.enqueue(PlayerCommand::CancelSite);
    engine.tick();
    assert!(site_over(&engine.ecs, Position::primary(5, 6)).is_none());
    assert_eq!(held(&engine, player, cost[0].0), cost[0].1);
}
