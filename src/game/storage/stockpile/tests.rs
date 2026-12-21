//! Tests of marking stockpiles and of where things are carried: the
//! tiles a drag marks, and the tiers in order (a unit with room, an empty
//! floor tile, one with the same kind, any).

use super::*;
use crate::game::engine::GameEngine;
use crate::game::equipment::Contents;
use crate::game::grid::GridId;
use crate::game::test_support::engine_with_test_room;
use crate::game::world::TileKind;

const STEEL: u16 = 4;
const RATION: u16 = 2;

fn at(x: u16, y: u16) -> Position {
    Position::primary(x, y)
}

/// The test room with a storage tile at `(x, y)`.
fn with_storage(x: u16, y: u16) -> GameEngine {
    let mut engine = engine_with_test_room();
    let map = &mut engine.base_level_mut().tile_map;
    map.set_tile(x, y, TileKind::Storage).unwrap();
    crate::game::storage::spawn_units(&mut engine.ecs);
    engine
}

fn loose(
    engine: &mut GameEngine,
    kind: u16,
    count: u16,
    (x, y): (u16, u16),
) -> bevy_ecs::entity::Entity {
    let item = engine.defs().new_item(kind, count);
    engine.spawn_with_id((at(x, y), item))
}

fn target_of(engine: &GameEngine, item: bevy_ecs::entity::Entity) -> Option<Position> {
    let from = *engine.ecs.get::<Position>(item).unwrap();
    Stockpiles::survey(&engine.ecs, engine.grids()).target(&engine.ecs, engine.grids(), item, from)
}

#[test]
fn a_drag_marks_floor_and_storage_and_skips_walls_and_space() {
    let mut engine = with_storage(3, 3);
    let map = &mut engine.base_level_mut().tile_map;
    map.set_tile(4, 3, TileKind::Wall).unwrap();
    map.set_tile(2, 4, TileKind::Space).unwrap();
    let all = Some(StockpileFilter::All);
    // x = 0 is the room's wall: 15 tiles less three, the wall, space.
    let tiles = engine.plan_stockpile(at(0, 2), at(4, 4), all);
    assert_eq!(tiles.len(), 10);
    assert!(tiles.contains(&at(3, 3)), "the storage tile");
    assert!(!tiles.contains(&at(4, 3)) && !tiles.contains(&at(2, 4)));
    assert_eq!(engine.mark_stockpile(at(0, 2), at(4, 4), all), 10);
    assert_eq!(filter_at(engine.grids(), at(3, 3)), all);
    assert_eq!(filter_at(engine.grids(), at(4, 3)), None);
    // Marked again as they are, nothing changes; as food, all of them.
    assert_eq!(engine.mark_stockpile(at(0, 2), at(4, 4), all), 0);
    let food = Some(StockpileFilter::Food);
    assert_eq!(engine.mark_stockpile(at(1, 2), at(1, 2), food), 1);
    assert_eq!(engine.stockpiles_on(GridId::PRIMARY, 0).len(), 10);
    // Taken away.
    assert_eq!(engine.mark_stockpile(at(0, 0), at(9, 9), None), 10);
    assert!(zones(engine.grids()).is_empty());
}

#[test]
fn nothing_is_marked_on_a_grid_not_the_player_s() {
    let mut engine = engine_with_test_room();
    let other = crate::game::test_support::add_second_grid(&mut engine);
    let grid = engine.grids_mut().get_mut(other).unwrap();
    grid.owner = crate::game::grid::GridOwner::Neutral;
    let a = Position::new(other, 2, 2, 0);
    let b = Position::new(other, 4, 4, 0);
    assert_eq!(engine.mark_stockpile(a, b, Some(StockpileFilter::All)), 0);
}

#[test]
fn a_unit_with_room_first_then_empty_floor_then_like_with_like() {
    let mut engine = with_storage(7, 7);
    let all = Some(StockpileFilter::All);
    // The unit, far; floor at (2, 7) and (3, 7); the steel at (2, 2).
    engine.mark_stockpile(at(7, 7), at(7, 7), all);
    engine.mark_stockpile(at(2, 7), at(3, 7), all);
    let steel = loose(&mut engine, STEEL, 5, (2, 2));
    assert_eq!(target_of(&engine, steel), Some(at(7, 7)), "into the unit");
    // The unit full: the nearest empty floor.
    let unit = crate::game::storage::unit_at(&engine.ecs, at(7, 7)).unwrap();
    let crates = engine.defs().new_item(19, 1);
    let mut held = Vec::new();
    for _ in 0..40 {
        let b = engine.spawn_with_id(crates);
        held.push(b);
    }
    engine.ecs.entity_mut(unit).insert(Contents(held));
    assert_eq!(target_of(&engine, steel), Some(at(2, 7)));
    // Something on it: the other, still empty.
    loose(&mut engine, RATION, 1, (2, 7));
    assert_eq!(target_of(&engine, steel), Some(at(3, 7)));
    // Both taken: the one with steel on it, though farther.
    loose(&mut engine, STEEL, 1, (3, 7));
    assert_eq!(target_of(&engine, steel), Some(at(3, 7)));
}

#[test]
fn only_a_stockpile_that_takes_it_and_what_is_on_its_way_counts() {
    let mut engine = engine_with_test_room();
    engine.mark_stockpile(at(2, 7), at(2, 7), Some(StockpileFilter::Food));
    engine.mark_stockpile(at(5, 7), at(6, 7), Some(StockpileFilter::Materials));
    let steel = loose(&mut engine, STEEL, 5, (2, 2));
    let ration = loose(&mut engine, RATION, 1, (2, 2));
    assert_eq!(target_of(&engine, ration), Some(at(2, 7)));
    assert_eq!(target_of(&engine, steel), Some(at(5, 7)));
    // A stack on its way to (5, 7): the next goes to (6, 7).
    let mut piles = Stockpiles::survey(&engine.ecs, engine.grids());
    piles.bring(&engine.ecs, steel, at(5, 7), 5);
    let other = loose(&mut engine, STEEL, 2, (2, 3));
    let next = piles.target(&engine.ecs, engine.grids(), other, at(2, 3));
    assert_eq!(next, Some(at(6, 7)));
    // Nothing takes a wrench but `All`.
    let wrench = loose(&mut engine, 1, 1, (2, 2));
    assert_eq!(target_of(&engine, wrench), None);
}
