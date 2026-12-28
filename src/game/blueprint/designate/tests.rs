//! Tests of planning many blueprints at once: lines, the layers a mass
//! deconstruct takes, and cancelling in a rectangle.

use super::*;
use crate::game::construction::Structure;
use crate::game::engine::GameEngine;
use crate::game::reservations::{reserve, ReservedFor};
use crate::game::test_support::engine_with_test_room;
use crate::game::world::SubfloorKind;

fn at(x: u16, y: u16) -> Position {
    Position::primary(x, y)
}

fn xy(tiles: &[Position]) -> Vec<(u16, u16)> {
    tiles.iter().map(|p| (p.x, p.y)).collect()
}

#[test]
fn a_line_is_one_tile_a_row_or_a_column() {
    assert_eq!(xy(&line_tiles(at(4, 4), at(4, 4))), [(4, 4)]);
    assert_eq!(
        xy(&line_tiles(at(2, 4), at(5, 5))),
        [(2, 4), (3, 4), (4, 4), (5, 4)]
    );
    assert_eq!(
        xy(&line_tiles(at(4, 2), at(5, 5))),
        [(4, 2), (4, 3), (4, 4), (4, 5)]
    );
}

#[test]
fn a_line_runs_back_and_up_too() {
    assert_eq!(
        xy(&line_tiles(at(5, 4), at(3, 3))),
        [(5, 4), (4, 4), (3, 4)]
    );
    assert_eq!(
        xy(&line_tiles(at(4, 6), at(3, 4))),
        [(4, 6), (4, 5), (4, 4)]
    );
}

#[test]
fn a_diagonal_line_is_a_row() {
    assert_eq!(
        xy(&line_tiles(at(2, 2), at(4, 4))),
        [(2, 2), (3, 2), (4, 2)]
    );
    assert_eq!(
        xy(&line_tiles(at(4, 4), at(2, 2))),
        [(4, 4), (3, 4), (2, 4)]
    );
}

/// The test room with, on row 2: a wall at x 2, floor at x 3, bare
/// subfloor at x 4.
fn layered() -> GameEngine {
    let mut engine = engine_with_test_room();
    let map = engine.tile_map_mut();
    map.set_tile(2, 2, TileKind::Wall).unwrap();
    map.set_tile(4, 2, TileKind::Subfloor).unwrap();
    for x in 2..=4 {
        map.set_subfloor(x, 2, true).unwrap();
    }
    engine
}

#[test]
fn only_the_highest_layer_in_the_rectangle_is_taken_down() {
    let engine = layered();
    let plan = engine.plan_deconstruct(at(2, 2), at(4, 2));
    assert_eq!(plan, [(at(2, 2), SiteAction::Deconstruct)], "the wall only");
    let plan = engine.plan_deconstruct(at(3, 2), at(4, 2));
    assert_eq!(
        plan,
        [(at(3, 2), SiteAction::Deconstruct)],
        "the floor only"
    );
    let plan = engine.plan_deconstruct(at(4, 2), at(4, 2));
    assert_eq!(plan, [(at(4, 2), SiteAction::Deconstruct)], "the subfloor");
}

#[test]
fn on_bare_subfloor_what_is_laid_comes_up_first() {
    let mut engine = layered();
    engine
        .tile_map_mut()
        .lay(4, 2, SubfloorKind::Cable)
        .unwrap();
    let plan = engine.plan_deconstruct(at(4, 2), at(4, 2));
    assert_eq!(plan, [(at(4, 2), SiteAction::TakeUp(SubfloorKind::Cable))]);
}

#[test]
fn a_mass_deconstruct_places_one_blueprint_a_tile_once() {
    let mut engine = layered();
    assert_eq!(engine.deconstruct_rect(at(1, 1), at(4, 3)), 1);
    assert_eq!(
        engine.deconstruct_rect(at(1, 1), at(4, 3)),
        0,
        "already planned"
    );
    assert_eq!(engine.blueprints_in(at(0, 0), at(9, 9)), [at(2, 2)]);
}

#[test]
fn a_line_of_walls_is_planned_where_walls_can_go() {
    let mut engine = layered();
    let wall = SiteAction::Build(Structure::Wall);
    let plan = engine.plan_line(at(1, 2), at(3, 2), wall, None);
    let can: Vec<bool> = plan.iter().map(|p| p.action.is_some()).collect();
    assert_eq!(can, [true, false, true], "not on the wall already there");
    assert_eq!(engine.place_line(at(1, 2), at(3, 2), wall, None, &[]), 2);
    assert_eq!(
        engine.blueprints_in(at(0, 0), at(9, 9)),
        [at(1, 2), at(3, 2)]
    );
}

#[test]
fn cancelling_a_rectangle_frees_what_was_set_aside() {
    let mut engine = engine_with_test_room();
    let wall = SiteAction::Build(Structure::Wall);
    engine.place_line(at(2, 6), at(6, 6), wall, None, &[]);
    let (bp, _) = blueprints_in(&engine.ecs, at(3, 6), at(3, 6))[0];
    let owner = engine.ecs.get::<PersistId>(bp).unwrap().0;
    let steel = engine.defs().new_item(4, 1);
    let steel = engine.spawn_with_id((at(3, 7), steel));
    assert!(reserve(&mut engine.ecs, steel, owner, None));
    assert_eq!(engine.cancel_in(at(3, 5), at(4, 7)), 2);
    assert_eq!(
        xy(&engine.blueprints_in(at(0, 0), at(9, 9))),
        [(2, 6), (5, 6), (6, 6)]
    );
    assert!(engine.ecs.get::<ReservedFor>(steel).is_none());
}

#[test]
fn one_drag_cancels_blueprints_and_sites_and_gives_back_what_sites_cost() {
    use crate::game::construction::ConstructionSite;
    use crate::game::reservations::reserve;
    let mut engine = engine_with_test_room();
    // A blueprint with steel set aside for it.
    let wall = SiteAction::Build(Structure::Wall);
    engine.place_line(at(2, 6), at(2, 6), wall, None, &[]);
    let (bp, _) = blueprints_in(&engine.ecs, at(2, 6), at(2, 6))[0];
    let owner = engine.ecs.get::<PersistId>(bp).unwrap().0;
    let steel = engine.defs().new_item(4, 1);
    let steel = engine.spawn_with_id((at(1, 7), steel));
    assert!(reserve(&mut engine.ecs, steel, owner, None));
    // A build site, its cost spent; a site taking a wall down, on the wall.
    let door = SiteAction::Build(Structure::Door);
    engine.spawn_with_id((
        at(4, 6),
        ConstructionSite {
            action: door,
            progress: 0,
        },
    ));
    engine
        .base_level_mut()
        .tile_map
        .set_tile(6, 6, TileKind::Wall)
        .unwrap();
    let down = SiteAction::Deconstruct;
    engine.spawn_with_id((
        at(6, 6),
        ConstructionSite {
            action: down,
            progress: 0,
        },
    ));
    assert_eq!(
        engine.cancellable_in(at(1, 5), at(7, 7)),
        [at(2, 6), at(4, 6), at(6, 6)]
    );
    assert_eq!(engine.cancel_in(at(1, 5), at(7, 7)), 3);
    assert!(engine.cancellable_in(at(0, 0), at(9, 9)).is_empty());
    assert!(engine.ecs.get::<ReservedFor>(steel).is_none(), "freed");
    // The door's two steel lie on its tile; taking down cost nothing.
    let steel_at = |engine: &mut GameEngine, p: Position| -> u16 {
        let mut q = engine.ecs.query::<(&Position, &crate::game::world::Item)>();
        q.iter(&engine.ecs)
            .filter(|(pos, item)| **pos == p && item.item_type_id == 4)
            .map(|(_, item)| item.stack_count)
            .sum()
    };
    assert_eq!(steel_at(&mut engine, at(4, 6)), 2);
    assert_eq!(steel_at(&mut engine, at(6, 6)), 0, "nothing on the wall");
}

/// The space beside a docked ship is on the station's map too: a module
/// planned there goes on the ship, whose hull it hangs on, and crew build it
/// the way it was planned.
#[test]
fn a_module_can_be_planned_on_a_docked_ship() {
    use crate::game::grid::{GridId, TRANSFORM_UNITS_PER_TILE as TILE};
    let mut engine = GameEngine::new_demo_scene();
    engine.release_player();
    let ship = GridId(1);
    let spot = Position::new(ship, 13, 4, 0);
    let module = SiteAction::Build(Structure::MiningModule);
    let pose = engine.grids().get(ship).unwrap().transform;
    let middle = |v: u16| i64::from(v) * TILE + TILE / 2;
    let (x, y) = pose.to_parent(middle(spot.x), middle(spot.y));
    assert_eq!(
        engine.tile_at_point(x, y).map(|at| at.grid),
        Some(GridId::PRIMARY),
        "the station's empty tile is there as well"
    );
    assert_eq!(engine.build_tile_at(x, y, module, None), Some(spot));
    let plan = engine.plan_line(spot, spot, module, None)[0];
    assert_eq!((plan.facing, plan.can_be_built()), (Some(Heading::E), true));

    // Turned from the wall it shows there, but can't be planned.
    let away = Some(Heading::N);
    assert_eq!(engine.build_tile_at(x, y, module, away), Some(spot));
    assert!(!engine.plan_line(spot, spot, module, away)[0].can_be_built());
    assert_eq!(engine.place_line(spot, spot, module, away, &[]), 0);
    assert_eq!(engine.place_line(spot, spot, module, None, &[]), 1);
    assert_eq!(engine.blueprints_on(ship, 0)[0].facing, Some(Heading::E));
}

/// What a plan was turned to outlives its blueprint and its site, however
/// its builder stands.
#[test]
fn what_is_built_faces_the_way_it_was_planned() {
    use crate::game::world::PlayerCommand;
    for way in Heading::ALL {
        let mut engine = layered();
        let bunk = SiteAction::Build(Structure::Bunk);
        let spot = at(3, 2);
        assert_eq!(engine.place_line(spot, spot, bunk, Some(way), &[]), 1);
        let who = engine.player().unwrap();
        engine.ecs.entity_mut(who).insert((at(3, 3), Heading::N));
        for (kind, count) in bunk.cost(engine.defs()).into_owned() {
            crate::game::test_support::give(&mut engine, who, kind, count);
        }
        engine.enqueue(PlayerCommand::PlaceSite { action: bunk });
        for _ in 0..200 {
            engine.tick();
        }
        let map = engine.tile_map();
        assert_eq!(map.tile(3, 2), Some(TileKind::Bunk));
        assert_eq!(map.heading(3, 2), way);
    }
}

#[test]
fn the_tiles_objects_cover_are_those_an_object_is_found_on() {
    let engine = GameEngine::new_demo_scene();
    let covered = covered_tiles(&engine.ecs);
    let mut found = 0;
    for grid in engine.grids().iter() {
        for (z, level) in grid.levels.iter() {
            let (w, h) = (level.tile_map.width(), level.tile_map.height());
            for (x, y) in (0..h).flat_map(|y| (0..w).map(move |x| (x, y))) {
                let at = Position::new(grid.id, x, y, z);
                let object = crate::game::objects::object_at(&engine.ecs, at);
                assert_eq!(covered.contains(&at), object.is_some(), "{at:?}");
                found += usize::from(object.is_some());
            }
        }
    }
    assert!(found > 4, "{found}");
}
