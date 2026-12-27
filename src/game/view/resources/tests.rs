//! Tests of the resource tally: what counts as stockpiled and as owned,
//! what is reserved, and finding the nearest stack.

use super::*;
use crate::game::allegiance::Allegiance;
use crate::game::defs::StockpileFilter;
use crate::game::equipment::StorageUnit;
use crate::game::grid::{GridId, GridOwner};
use crate::game::jobs::JobKind;
use crate::game::reservations::reserve;
use crate::game::test_support::engine_with_test_room;
use crate::game::world::TileKind;

const STEEL: u16 = 4;
const BOX: u16 = 19;

fn at(x: u16, y: u16) -> Position {
    Position::primary(x, y)
}

/// The test room, a storage unit at (3, 3), (2, 2) to (4, 4) a stockpile.
fn room() -> GameEngine {
    let mut engine = engine_with_test_room();
    let map = &mut engine.base_level_mut().tile_map;
    map.set_tile(3, 3, TileKind::Storage).unwrap();
    crate::game::storage::spawn_units(&mut engine.ecs);
    engine.mark_stockpile(at(2, 2), at(4, 4), Some(StockpileFilter::All));
    engine
}

fn loose(engine: &mut GameEngine, kind: u16, count: u16, at: Position) -> Entity {
    let item = engine.defs().new_item(kind, count);
    engine.spawn_with_id((at, item))
}

/// `count` steel put straight into `container`.
fn put_in(engine: &mut GameEngine, container: Entity, count: u16) {
    let item = engine.defs().new_item(STEEL, count);
    let item = engine.spawn_with_id(item);
    if engine.ecs.get::<Contents>(container).is_none() {
        engine
            .ecs
            .entity_mut(container)
            .insert(Contents(Default::default()));
    }
    let mut contents = engine.ecs.get_mut::<Contents>(container).unwrap();
    contents.0.push(item);
}

/// `(stockpiled, owned)` steel.
fn steel(engine: &GameEngine) -> (Amount, Amount) {
    let all = engine.resources();
    let row = all.iter().flat_map(|c| &c.rows).find(|r| r.item == STEEL);
    row.map(|r| (r.stockpiled, r.owned)).unwrap()
}

fn totals(engine: &GameEngine) -> (u32, u32) {
    let (stockpiled, owned) = steel(engine);
    (stockpiled.total, owned.total)
}

#[test]
fn stockpiles_count_floors_units_and_boxes_and_owned_counts_the_rest() {
    let mut engine = room();
    let (s0, o0) = totals(&engine);
    loose(&mut engine, STEEL, 5, at(2, 2));
    assert_eq!(totals(&engine), (s0 + 5, o0 + 5), "loose on the stockpile");
    let unit = read::with::<StorageUnit>(&engine.ecs)
        .find(|(e, _)| e.get::<Position>() == Some(&at(3, 3)))
        .map(|(e, _)| e.id())
        .unwrap();
    put_in(&mut engine, unit, 7);
    assert_eq!(totals(&engine), (s0 + 12, o0 + 12), "in the unit");
    let crate_ = loose(&mut engine, BOX, 1, at(4, 4));
    put_in(&mut engine, crate_, 2);
    assert_eq!(totals(&engine), (s0 + 14, o0 + 14), "in a box there");
    loose(&mut engine, STEEL, 11, at(6, 6));
    assert_eq!(totals(&engine), (s0 + 14, o0 + 25), "off the stockpile");
}

#[test]
fn owned_counts_what_our_people_carry_and_not_what_raiders_do() {
    let mut engine = GameEngine::new_demo_scene();
    let (s0, o0) = totals(&engine);
    let who = engine.player().unwrap();
    // On a stockpile tile, but in their bag.
    let here = engine.player_position().unwrap();
    engine.mark_stockpile(here, here, Some(StockpileFilter::All));
    let bag = carried(&engine.ecs, who)
        .into_iter()
        .map(|c| c.item)
        .find(|&i| outside::storage_def(&engine.ecs, i).is_some());
    let bag = bag.expect("a container worn");
    put_in(&mut engine, bag, 3);
    assert_eq!(totals(&engine), (s0, o0 + 3));
    engine
        .ecs
        .entity_mut(who)
        .insert(Allegiance(GridOwner::Faction(1)));
    assert!(totals(&engine).1 < o0 + 3, "a raider's is not ours");
}

#[test]
fn a_derelicts_items_are_nobodys_until_the_grid_is_ours() {
    let mut engine = GameEngine::new_demo_scene();
    let derelict = engine.grids().iter().find(|g| g.name == "Derelict");
    let derelict = derelict.unwrap().id;
    let before = totals(&engine);
    let spot = Position::new(derelict, 3, 3, 0);
    loose(&mut engine, STEEL, 9, spot);
    assert_eq!(totals(&engine), before);
    engine.grids_mut().get_mut(derelict).unwrap().owner = GridOwner::Player;
    assert!(totals(&engine).1 >= before.1 + 9);
}

#[test]
fn what_is_claimed_for_a_blueprint_is_reserved_and_tidying_is_not() {
    let mut engine = room();
    let (s0, _) = steel(&engine);
    let claimed = loose(&mut engine, STEEL, 5, at(2, 2));
    let tidied = loose(&mut engine, STEEL, 4, at(2, 3));
    loose(&mut engine, STEEL, 6, at(2, 4));
    assert!(reserve(&mut engine.ecs, claimed, 77, None));
    assert!(reserve(&mut engine.ecs, tidied, STOCKPILE_OWNER, None));
    let (now, owned) = steel(&engine);
    assert_eq!(now.total, s0.total + 15);
    assert_eq!(now.reserved, s0.reserved + 5);
    assert_eq!(now.available(), now.total - now.reserved);
    assert_eq!(owned.available(), owned.total - owned.reserved);
}

#[test]
fn a_stack_someone_goes_to_fetch_is_reserved_as_far_as_wanted() {
    let mut engine = room();
    let (s0, _) = steel(&engine);
    let stack = loose(&mut engine, STEEL, 10, at(2, 2));
    let source_item = engine.ecs.get::<PersistId>(stack).unwrap().0;
    let haul = |count| {
        JobAssignment::new(JobKind::HaulToBlueprint {
            blueprint: 77,
            item_type: STEEL,
            count,
            source: at(2, 2),
            source_item,
            target: at(6, 6),
        })
    };
    let who = engine.player().unwrap();
    engine.ecs.entity_mut(who).insert(haul(4));
    assert_eq!(steel(&engine).0.reserved, s0.reserved + 4);
    engine.ecs.entity_mut(who).insert(haul(40));
    let all = steel(&engine).0;
    assert_eq!(all.reserved, s0.reserved + 10, "no more than there is");
    // Claimed now: counted once.
    reserve(&mut engine.ecs, stack, 77, None);
    assert_eq!(steel(&engine).0.reserved, s0.reserved + 10);
}

#[test]
fn every_kind_is_in_one_broad_group() {
    let engine = room();
    let all = engine.resources();
    let kinds: usize = all.iter().map(|c| c.rows.len()).sum();
    assert_eq!(kinds, engine.defs().items.len());
    let of = |name: &str| {
        let has = |c: &&ResourceCategory| c.rows.iter().any(|r| r.name == name);
        all.iter().find(has).unwrap().group
    };
    assert_eq!(of("Steel Sheet"), ResourceGroup::Materials);
    assert_eq!(of("Battery"), ResourceGroup::Fuel);
    assert_eq!(of("Pistol Round"), ResourceGroup::Weapons);
    assert_eq!(of("Wrench"), ResourceGroup::Tools);
    assert_eq!(of("Backpack"), ResourceGroup::Clothing);
    let groups: Vec<_> = all.iter().map(|c| c.group).collect();
    assert_eq!(groups, ResourceGroup::ALL);
}

#[test]
fn the_nearest_stack_is_by_level_then_distance() {
    let mut engine = room();
    const FUEL: u16 = 95;
    let from = |x: i64, y: i64| (x * TILE, y * TILE);
    assert_eq!(engine.nearest_resource(FUEL, true, from(0, 0)), None);
    loose(&mut engine, FUEL, 1, at(2, 2));
    loose(&mut engine, FUEL, 1, at(4, 4));
    loose(&mut engine, FUEL, 1, at(8, 8));
    let near = |owned, p| engine.nearest_resource(FUEL, owned, p).map(|(at, _)| at);
    assert_eq!(near(false, from(1, 1)), Some(at(2, 2)));
    assert_eq!(near(false, from(9, 9)), Some(at(4, 4)), "in a stockpile");
    assert_eq!(near(true, from(9, 9)), Some(at(8, 8)));
}

#[test]
fn a_loaded_game_counts_the_same_and_counting_changes_nothing() {
    let mut engine = GameEngine::new_demo_scene();
    for _ in 0..50 {
        engine.tick();
    }
    let hash = engine.canonical_hash();
    let before = engine.resources();
    assert_eq!(engine.canonical_hash(), hash);
    let loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    assert_eq!(loaded.resources(), before);
    assert_eq!(before.len(), ResourceGroup::ALL.len());
    assert!(before
        .iter()
        .any(|c| c.rows.iter().any(|r| r.owned.total > 0)));
    assert!(engine.grids().get(GridId::PRIMARY).is_some());
}
