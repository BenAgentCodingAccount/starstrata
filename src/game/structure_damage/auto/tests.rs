//! Tests of mending planned by hits: repairs and rebuilds on the player's
//! grid, once each, never elsewhere, never again once cancelled, and done
//! by idle crew.

use super::*;
use crate::game::attack::Attack;
use crate::game::blueprint::cancel_blueprint;
use crate::game::construction::Structure;
use crate::game::engine::GameEngine;
use crate::game::equipment::Equipment;
use crate::game::medical::DamageKind;
use crate::game::schedule::with_grids;
use crate::game::structure_damage::hit_tile;
use crate::game::test_support::*;
use crate::game::view::BlueprintView;
use crate::game::world::TileKind;

const SPOT: (u16, u16) = (3, 3);
const SHOT: Attack = Attack::new(100, DamageKind::Brute);
const BREACH: Attack = Attack {
    demolition_pct: 1000,
    ..SHOT
};

/// The test room, the player in it, with a wall at [`SPOT`].
fn room() -> GameEngine {
    let mut engine = engine_with_test_room();
    engine
        .tile_map_mut()
        .set_tile(SPOT.0, SPOT.1, TileKind::Wall)
        .unwrap();
    engine
}

fn hit_at(engine: &mut GameEngine, at: Position, attack: Attack) -> TileHit {
    with_grids(&mut engine.ecs, |w, g| hit_tile(w, g, at, attack))
}

fn hit(engine: &mut GameEngine, attack: Attack) -> TileHit {
    hit_at(engine, Position::primary(SPOT.0, SPOT.1), attack)
}

fn planned(engine: &GameEngine) -> Vec<BlueprintView> {
    engine.blueprints_on(GridId::PRIMARY, 0)
}

#[test]
fn damage_on_the_players_grid_plans_its_repair() {
    let mut engine = room();
    assert!(matches!(hit(&mut engine, SHOT), TileHit::Damaged { .. }));
    let plans = planned(&engine);
    assert_eq!(plans.len(), 1);
    assert!(matches!(plans[0].action, SiteAction::Repair(_)));
    assert!(plans[0].auto);
    assert_eq!(plans[0].at, Position::primary(SPOT.0, SPOT.1));
}

#[test]
fn a_break_plans_one_rebuild_in_place_of_the_repair() {
    let mut engine = room();
    hit(&mut engine, SHOT);
    assert!(matches!(
        hit(&mut engine, BREACH),
        TileHit::Broken {
            was: TileKind::Wall
        }
    ));
    let plans = planned(&engine);
    assert_eq!(plans.len(), 1, "{plans:?}");
    assert_eq!(plans[0].action, SiteAction::Build(Structure::Wall));
}

#[test]
fn hits_again_keep_one_blueprint_for_what_the_tile_needs_now() {
    let mut engine = room();
    hit(&mut engine, SHOT);
    let first = planned(&engine)[0].action;
    for _ in 0..3 {
        hit(&mut engine, SHOT);
    }
    let plans = planned(&engine);
    assert_eq!(plans.len(), 1);
    let map = engine.tile_map();
    let now = Repair::needed_at(engine.defs(), map, SPOT.0, SPOT.1).unwrap();
    assert_eq!(plans[0].action, SiteAction::Repair(now));
    assert_ne!(plans[0].action, first, "worse damage, a dearer repair");
}

#[test]
fn a_blueprint_the_player_placed_is_left_alone() {
    let mut engine = room();
    let at = Position::primary(SPOT.0, SPOT.1);
    let mine = with_grids(&mut engine.ecs, |w, g| {
        place_blueprint(w, g, at, SiteAction::Deconstruct, false)
    });
    assert!(mine.is_some());
    hit(&mut engine, SHOT);
    let plans = planned(&engine);
    assert_eq!(plans.len(), 1);
    assert_eq!(plans[0].action, SiteAction::Deconstruct);
    assert!(!plans[0].auto);
}

#[test]
fn nothing_is_planned_on_a_neutral_grid_or_where_nobody_sees() {
    let mut engine = room();
    let other = add_second_grid(&mut engine);
    let wall = Position {
        grid: other,
        ..Position::primary(2, 2)
    };
    let map = &mut engine
        .grids_mut()
        .get_mut(other)
        .unwrap()
        .level_mut(0)
        .unwrap()
        .tile_map;
    map.set_tile(2, 2, TileKind::Wall).unwrap();
    spawn_with_id(
        &mut engine.ecs,
        (
            Position {
                grid: other,
                ..Position::primary(4, 4)
            },
            crate::game::test_room::Crew,
        ),
    );
    assert!(matches!(
        hit_at(&mut engine, wall, BREACH),
        TileHit::Broken { .. }
    ));
    assert!(
        engine.blueprints_on(other, 0).is_empty(),
        "the outpost is not ours"
    );

    let mut alone = room();
    for who in people(&alone.ecs).map(|e| e.id()).collect::<Vec<_>>() {
        alone.ecs.despawn(who);
    }
    hit(&mut alone, BREACH);
    assert!(planned(&alone).is_empty(), "nobody aboard to see it");
}

#[test]
fn a_cancelled_rebuild_stays_cancelled() {
    let mut engine = room();
    hit(&mut engine, BREACH);
    let bp = read::with::<Blueprint>(&engine.ecs)
        .next()
        .map(|(e, _)| e.id())
        .unwrap();
    cancel_blueprint(&mut engine.ecs, bp);
    for _ in 0..100 {
        engine.tick();
    }
    assert!(planned(&engine).is_empty());
}

#[test]
fn idle_crew_mend_the_damage() {
    let mut engine = room();
    engine.release_player();
    spawn_crew_at(&mut engine, 2, 6);
    let who = crew_entity_at(&mut engine, 2, 6).unwrap();
    engine.ecs.entity_mut(who).insert(Equipment::default());
    let steel = engine.defs().new_item(4, 5);
    engine.spawn_with_id((Position::primary(6, 6), steel));
    hit(&mut engine, SHOT);
    assert_ne!(engine.tile_map().damage(SPOT.0, SPOT.1), 0);
    for _ in 0..1500 {
        if engine.tile_map().damage(SPOT.0, SPOT.1) == 0 {
            break;
        }
        engine.tick();
    }
    assert_eq!(engine.tile_map().damage(SPOT.0, SPOT.1), 0, "mended");
    assert_eq!(engine.tile_map().tile(SPOT.0, SPOT.1), Some(TileKind::Wall));
    assert!(planned(&engine).is_empty());
    assert_eq!(sites_at(&mut engine, SPOT.0, SPOT.1), 0);
}

use crate::game::spawn_with_id;
