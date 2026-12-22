//! Tests of tiles and pieces with nothing holding them up.

use super::*;
use crate::game::construction::{ConstructionSite, SiteAction, SITE_WORK};
use crate::game::equipment::Contents;
use crate::game::level::{Level, Levels};
use crate::game::medical::Body;
use crate::game::storage::unit_at;
use crate::game::test_support::*;
use crate::game::world::{Decoration, SubfloorKind, Underlay, WorkingOn};

const STEEL: u16 = 4;
const CABLE: u16 = 5;
const PARTS: u16 = 6;
/// The tile left hanging, in the middle of [`ship`]'s hole.
const ISLE: (u16, u16) = (5, 5);

fn at((x, y): (u16, u16), z: i16) -> Position {
    Position::new(GridId::PRIMARY, x, y, z)
}

/// Floor on subfloor over `underlay`, 11×11.
fn deck(underlay: Underlay) -> TileMap {
    let mut map = TileMap::filled(11, 11, TileKind::Floor);
    map.set_underlay(underlay);
    for i in 0..121 {
        map.set_subfloor(i % 11, i / 11, true).unwrap();
    }
    map
}

/// A player's grid of `levels` decks, the lowest at z 0 over space, each
/// but the lowest over a hole. On level `z` the tiles round [`ISLE`] are
/// gone, but for the one north of it.
fn ship(levels: i16, z: i16) -> GameEngine {
    let maps = (0..levels).map(|z| {
        Level::new(deck(if z == 0 {
            Underlay::Space
        } else {
            Underlay::Open
        }))
    });
    let mut engine = GameEngine::new(TileMap::filled(1, 1, TileKind::Floor));
    let mut grids = Grids::new();
    let levels = Levels::from_levels(0, maps.collect()).unwrap();
    grids.spawn_grid(levels, GridTransform::default(), true);
    engine.ecs.insert_resource(grids);
    engine.grids_mut().primary_mut().owner = crate::game::grid::GridOwner::Player;
    let gone = if z == 0 {
        TileKind::Space
    } else {
        TileKind::Open
    };
    for beside in [(6, 5), (5, 6), (4, 5)] {
        set(&mut engine, at(beside, z), gone);
        let map = map_mut(&mut engine, z);
        map.set_subfloor(beside.0, beside.1, false).unwrap();
    }
    engine
}

fn map_mut(engine: &mut GameEngine, z: i16) -> &mut TileMap {
    let grid = engine.grids_mut().primary_mut();
    &mut grid.level_mut(z).unwrap().tile_map
}

fn set(engine: &mut GameEngine, p: Position, kind: TileKind) {
    map_mut(engine, p.z).set_tile(p.x, p.y, kind).unwrap();
}

fn tile(engine: &GameEngine, p: Position) -> TileKind {
    let level = engine.grids().primary().level(p.z).unwrap();
    level.tile_map.tile(p.x, p.y).unwrap()
}

/// Take away the last tile joined to the isle, as damage or a crew would,
/// and run the collapse.
fn cut_loose(engine: &mut GameEngine, z: i16) {
    let north = at((5, 4), z);
    let gone = if z == 0 {
        TileKind::Space
    } else {
        TileKind::Open
    };
    set(engine, north, gone);
    changed(engine, north);
}

fn changed(engine: &mut GameEngine, p: Position) {
    engine
        .ecs
        .get_resource_or_insert_with(ChangedTiles::default)
        .0
        .push(p);
    collapse_system(&mut engine.ecs);
}

/// Someone whole at `p`.
fn person(engine: &mut GameEngine, p: Position) -> Entity {
    let body = Body::whole(crate::game::medical::BloodType::default());
    engine.spawn_with_id((p, Crew, Heading::S, body))
}

/// Everything loose, as `(place, kind, count)`, sorted.
fn loose(engine: &mut GameEngine) -> Vec<(Position, u16, u16)> {
    let mut q = engine.ecs.query::<(&Position, &Item)>();
    let mut all: Vec<_> = q
        .iter(&engine.ecs)
        .map(|(p, i)| (*p, i.item_type_id, i.stack_count))
        .collect();
    all.sort_by_key(|(p, kind, n)| (p.z, p.y, p.x, *kind, *n));
    all
}

/// How many of `kind` lie loose, anywhere.
fn count(engine: &mut GameEngine, kind: u16) -> u16 {
    let all = loose(engine);
    all.iter().filter(|l| l.1 == kind).map(|l| l.2).sum()
}

#[test]
fn a_floor_cut_off_falls_to_the_level_below_in_all_its_parts() {
    let mut engine = ship(2, 1);
    let isle = at(ISLE, 1);
    map_mut(&mut engine, 1)
        .lay(5, 5, SubfloorKind::Cable)
        .unwrap();
    let apple = engine.defs().new_item(1, 1);
    engine.spawn_with_id((isle, apple));
    changed(&mut engine, at((6, 5), 1));
    assert_eq!(
        tile(&engine, isle),
        TileKind::Floor,
        "one tile still holds it"
    );
    cut_loose(&mut engine, 1);
    assert_eq!(tile(&engine, isle), TileKind::Open);
    let map = map_mut(&mut engine, 1);
    assert!(!map.has_subfloor(5, 5) && map.laid(5, 5).is_empty());
    // Floor and subfloor, a cable, and the item that lay there.
    assert!(loose(&mut engine).iter().all(|l| l.0 == at(ISLE, 0)));
    assert_eq!(count(&mut engine, STEEL), 2);
    assert_eq!(count(&mut engine, CABLE), 1);
    assert_eq!(count(&mut engine, 1), 1);
    assert_eq!(engine.take_notice(), Some(GAVE_WAY));
}

#[test]
fn bare_subfloor_falls_too_and_a_machine_comes_apart_with_its_floor() {
    let mut engine = ship(2, 1);
    set(&mut engine, at(ISLE, 1), TileKind::Subfloor);
    cut_loose(&mut engine, 1);
    assert_eq!(tile(&engine, at(ISLE, 1)), TileKind::Open);
    assert_eq!(count(&mut engine, STEEL), 1);

    let mut engine = ship(2, 1);
    set(&mut engine, at(ISLE, 1), TileKind::Machine);
    cut_loose(&mut engine, 1);
    assert_eq!(count(&mut engine, PARTS), 1, "the machine");
    assert_eq!(count(&mut engine, STEEL), 2, "its floor and subfloor");
}

#[test]
fn off_the_lowest_level_loose_items_are_gone_and_the_parts_stay_on_the_hull() {
    let mut engine = ship(1, 0);
    let isle = at(ISLE, 0);
    map_mut(&mut engine, 0)
        .lay(5, 5, SubfloorKind::Cable)
        .unwrap();
    let apple = engine.defs().new_item(1, 1);
    engine.spawn_with_id((isle, apple));
    cut_loose(&mut engine, 0);
    assert_eq!(tile(&engine, isle), TileKind::Space);
    assert_eq!(count(&mut engine, 1), 0, "vented below");
    assert_eq!(count(&mut engine, STEEL), 2);
    assert_eq!(count(&mut engine, CABLE), 1);
    for (p, ..) in loose(&mut engine) {
        assert_eq!(tile(&engine, p), TileKind::Floor, "on the hull: {p:?}");
    }
    // Nothing is left anywhere a save could not hold.
    assert!(GameEngine::from_sim_state(&engine.sim_state()).is_ok());
}

#[test]
fn over_space_all_the_way_down_is_the_same_as_the_lowest_level() {
    let mut engine = ship(2, 1);
    set(&mut engine, at(ISLE, 0), TileKind::Space);
    let apple = engine.defs().new_item(1, 1);
    engine.spawn_with_id((at(ISLE, 1), apple));
    cut_loose(&mut engine, 1);
    assert_eq!(count(&mut engine, 1), 0);
    assert!(loose(&mut engine).iter().all(|l| l.0.z == 1));
    assert_eq!(count(&mut engine, STEEL), 2);
}

#[test]
fn things_fall_through_every_hole_to_the_first_floor() {
    let mut engine = ship(3, 2);
    set(&mut engine, at(ISLE, 1), TileKind::Open);
    cut_loose(&mut engine, 2);
    assert!(loose(&mut engine).iter().all(|l| l.0 == at(ISLE, 0)));
    assert_eq!(count(&mut engine, STEEL), 2);
}

#[test]
fn a_wall_or_ladder_below_and_ground_hold_a_floor_up() {
    for holds in [TileKind::Wall, TileKind::Ladder, TileKind::CableRiser] {
        let mut engine = ship(2, 1);
        set(&mut engine, at(ISLE, 0), holds);
        cut_loose(&mut engine, 1);
        assert_eq!(tile(&engine, at(ISLE, 1)), TileKind::Floor, "{holds:?}");
        // Without it, the floor above falls, beside what is there now.
        set(&mut engine, at(ISLE, 0), TileKind::Floor);
        changed(&mut engine, at(ISLE, 0));
        assert_eq!(tile(&engine, at(ISLE, 1)), TileKind::Open, "{holds:?}");
    }
    let mut engine = ship(1, 0);
    map_mut(&mut engine, 0).set_underlay(Underlay::Ground);
    cut_loose(&mut engine, 0);
    assert_eq!(tile(&engine, at(ISLE, 0)), TileKind::Floor);
}

#[test]
fn a_wall_under_a_floor_hangs_from_it_and_both_fall_with_the_floor() {
    let mut engine = ship(2, 0);
    set(&mut engine, at(ISLE, 0), TileKind::Wall);
    cut_loose(&mut engine, 0);
    assert_eq!(
        tile(&engine, at(ISLE, 0)),
        TileKind::Wall,
        "from the deck above"
    );
    set(&mut engine, at(ISLE, 1), TileKind::Open);
    changed(&mut engine, at(ISLE, 1));
    assert_ne!(tile(&engine, at(ISLE, 0)), TileKind::Wall);
}

#[test]
fn storage_spills_and_wall_lights_sites_and_objects_give_their_cost() {
    let mut engine = ship(2, 1);
    let isle = at(ISLE, 1);
    set(&mut engine, isle, TileKind::Storage);
    crate::game::storage::sync_tile(
        &mut engine.ecs,
        isle,
        Some(crate::game::storage::Stands(TileKind::Storage, Heading::S)),
    );
    let unit = unit_at(&engine.ecs, isle).unwrap();
    let apple = engine.defs().new_item(1, 1);
    let id = engine.spawn_with_id(apple);
    engine.ecs.entity_mut(unit).insert(Contents(vec![id]));
    cut_loose(&mut engine, 1);
    assert_eq!(engine.ecs.get::<Position>(id), Some(&at(ISLE, 0)));
    assert!(unit_at(&engine.ecs, isle).is_none());

    // A site for a wall there: its steel comes back as well.
    let mut engine = ship(2, 1);
    let action = SiteAction::Build(crate::game::construction::Structure::Wall);
    engine.spawn_with_id((
        isle,
        ConstructionSite {
            action,
            progress: 0,
        },
    ));
    cut_loose(&mut engine, 1);
    assert_eq!(count(&mut engine, STEEL), 3);

    // An object standing on it.
    let mut engine = ship(2, 1);
    let kind = 1;
    let cost = engine.defs().decoration(kind).unwrap().cost.clone();
    let object = engine.spawn_with_id((isle, Decoration { kind }));
    cut_loose(&mut engine, 1);
    assert!(engine.ecs.get_entity(object).is_none());
    for (item, n) in cost {
        assert!(count(&mut engine, item) >= n, "item {item}");
    }
}

#[test]
fn someone_on_it_falls_and_is_hurt_in_the_same_tick() {
    let mut engine = ship(2, 1);
    let who = person(&mut engine, at(ISLE, 1));
    let north = at((5, 4), 1);
    set(&mut engine, north, TileKind::Open);
    engine
        .ecs
        .get_resource_or_insert_with(ChangedTiles::default)
        .0
        .push(north);
    engine.tick();
    assert_eq!(engine.ecs.get::<Position>(who), Some(&at(ISLE, 0)));
    let body = engine.ecs.get::<Body>(who).unwrap();
    assert!(body.damage() > 0);
}

#[test]
fn taking_up_the_last_floor_beside_it_brings_it_down() {
    // Through the game: a site worked to its end, not a tile set by hand.
    let mut engine = ship(2, 1);
    let north = at((5, 4), 1);
    set(&mut engine, north, TileKind::Subfloor);
    let who = person(&mut engine, at((5, 3), 1));
    engine
        .ecs
        .entity_mut(who)
        .insert((Heading::S, WorkingOn(north)));
    engine.spawn_with_id((
        north,
        ConstructionSite {
            action: SiteAction::Deconstruct,
            progress: SITE_WORK - 1,
        },
    ));
    engine.tick();
    assert_eq!(tile(&engine, north), TileKind::Open);
    assert_eq!(tile(&engine, at(ISLE, 1)), TileKind::Open);
    // The builder's refund lies at their feet; the rest fell.
    let below = (at(ISLE, 0), STEEL, 1);
    assert_eq!(
        loose(&mut engine),
        [below, below, (at((5, 3), 1), STEEL, 1)]
    );
}

/// Take row 4 of level `z` out, cutting rows 0 to 3 (44 tiles) off from the
/// larger rest, and run the collapse.
fn cut_in_two(engine: &mut GameEngine, z: i16) {
    let gone = if z == 0 {
        TileKind::Space
    } else {
        TileKind::Open
    };
    for x in 0..11 {
        set(engine, at((x, 4), z), gone);
        let mut noted = engine
            .ecs
            .get_resource_or_insert_with(ChangedTiles::default);
        noted.0.push(at((x, 4), z));
    }
    collapse_system(&mut engine.ecs);
}

#[test]
fn a_deck_cut_in_two_loses_its_smaller_part_whole() {
    let mut engine = ship(2, 1);
    let apple = engine.defs().new_item(1, 1);
    engine.spawn_with_id((at((2, 1), 1), apple));
    cut_in_two(&mut engine, 1);
    for (x, y) in (0..4).flat_map(|y| (0..11).map(move |x| (x, y))) {
        assert_eq!(tile(&engine, at((x, y), 1)), TileKind::Open);
    }
    assert_eq!(tile(&engine, at((5, 8), 1)), TileKind::Floor, "holds");
    assert!(loose(&mut engine).iter().all(|l| l.0.z == 0));
    assert!(loose(&mut engine).contains(&(at((2, 1), 0), 1, 1)));
    // Each came down as its floor and subfloor; the isle in the middle was
    // cut off by the same cut.
    assert_eq!(count(&mut engine, STEEL), 2 * (44 + 1));
}

#[test]
fn the_lowest_deck_cut_in_two_leaves_every_part_on_what_holds() {
    let mut engine = ship(1, 0);
    let apple = engine.defs().new_item(1, 1);
    engine.spawn_with_id((at((2, 1), 0), apple));
    cut_in_two(&mut engine, 0);
    assert_eq!(count(&mut engine, 1), 0, "gone into space");
    assert_eq!(count(&mut engine, STEEL), 2 * (44 + 1), "no part lost");
    assert!(loose(&mut engine).iter().all(|l| l.0.y >= 5));
}

#[test]
fn a_piece_several_levels_tall_falls_past_itself() {
    // Rows 0 to 3 of levels 1 and 2, joined by a wall between them.
    let mut engine = ship(3, 2);
    set(&mut engine, at((2, 2), 1), TileKind::Wall);
    // The rest of the two levels is joined as well.
    set(&mut engine, at((8, 8), 1), TileKind::Wall);
    for x in 0..11 {
        set(&mut engine, at((x, 4), 2), TileKind::Open);
    }
    cut_in_two(&mut engine, 1);
    for z in [1, 2] {
        assert_eq!(tile(&engine, at((2, 2), z)), TileKind::Open);
        assert_ne!(tile(&engine, at((8, 8), z)), TileKind::Open);
    }
    assert!(loose(&mut engine).iter().all(|l| l.0.z == 0));
    // Two floors and subfloors a column, and the wall.
    assert_eq!(count(&mut engine, STEEL), 2 * 88 + 1);
}

#[test]
fn a_deck_with_no_wall_under_it_does_not_fall_whole() {
    let mut engine = ship(2, 1);
    set(&mut engine, at((8, 8), 1), TileKind::Open);
    changed(&mut engine, at((8, 8), 1));
    assert_eq!(tile(&engine, at((9, 8), 1)), TileKind::Floor);
}

#[test]
fn a_piece_a_wall_below_holds_or_with_ground_or_rock_in_it_stays() {
    let mut engine = ship(2, 1);
    set(&mut engine, at((2, 2), 0), TileKind::Wall);
    cut_in_two(&mut engine, 1);
    assert_eq!(tile(&engine, at((9, 0), 1)), TileKind::Floor, "on the wall");

    let mut engine = ship(1, 0);
    set(&mut engine, at((2, 2), 0), TileKind::AsteroidRock);
    cut_in_two(&mut engine, 0);
    assert_eq!(tile(&engine, at((9, 0), 0)), TileKind::Floor, "on rock");
}

#[test]
fn a_piece_that_was_never_joined_falls_only_once_something_by_it_changes() {
    let mut engine = ship(1, 0);
    for x in 0..11 {
        set(&mut engine, at((x, 4), 0), TileKind::Space);
    }
    changed(&mut engine, at((8, 8), 0));
    assert_eq!(tile(&engine, at((2, 2), 0)), TileKind::Floor);
    changed(&mut engine, at((2, 2), 0));
    assert_eq!(tile(&engine, at((2, 2), 0)), TileKind::Space);
}

#[test]
fn the_demo_is_whole_grids_with_nothing_already_cut_off() {
    let engine = GameEngine::new_demo_scene();
    for grid in engine.grids().iter() {
        let (w, h) = grid.levels.size();
        let every: Vec<Position> = (grid.levels.zs())
            .flat_map(|z| (0..h).flat_map(move |y| (0..w).map(move |x| (x, y, z))))
            .map(|(x, y, z)| Position::new(grid.id, x, y, z))
            .collect();
        let start = std::time::Instant::now();
        let falls = pieces::hanging(grid, engine.defs(), &every);
        println!("{} {:?}", grid.name, start.elapsed());
        assert!(falls.is_empty(), "{}: {falls:?}", grid.name);
    }
}
