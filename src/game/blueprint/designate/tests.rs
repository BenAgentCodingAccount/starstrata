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
    let plan = engine.plan_line(at(1, 2), at(3, 2), wall);
    let can: Vec<bool> = plan.iter().map(|(_, a)| a.is_some()).collect();
    assert_eq!(can, [true, false, true], "not on the wall already there");
    assert_eq!(engine.place_line(at(1, 2), at(3, 2), wall), 2);
    assert_eq!(
        engine.blueprints_in(at(0, 0), at(9, 9)),
        [at(1, 2), at(3, 2)]
    );
}

#[test]
fn cancelling_a_rectangle_frees_what_was_set_aside() {
    let mut engine = engine_with_test_room();
    let wall = SiteAction::Build(Structure::Wall);
    engine.place_line(at(2, 6), at(6, 6), wall);
    let (bp, _) = blueprints_in(&engine.ecs, at(3, 6), at(3, 6))[0];
    let owner = engine.ecs.get::<PersistId>(bp).unwrap().0;
    let steel = engine.defs().new_item(4, 1);
    let steel = engine.spawn_with_id((at(3, 7), steel));
    assert!(reserve(&mut engine.ecs, steel, owner, None));
    assert_eq!(engine.cancel_blueprints_in(at(3, 5), at(4, 7)), 2);
    assert_eq!(
        xy(&engine.blueprints_in(at(0, 0), at(9, 9))),
        [(2, 6), (5, 6), (6, 6)]
    );
    assert!(engine.ecs.get::<ReservedFor>(steel).is_none());
}
