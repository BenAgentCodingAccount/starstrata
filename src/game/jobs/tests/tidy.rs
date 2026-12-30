//! Tests of tidying: loose things carried to stockpiles after every other
//! job, into a unit before onto the floor, one hauler a stack, and
//! stockpiles kept by a save.

use super::*;
use crate::game::equipment::carried::contents;
use crate::game::storage::stockpile::StockpileFilter;

const RATION: u16 = 2;

fn loose(engine: &mut GameEngine, kind: u16, count: u16, (x, y): (u16, u16)) -> Entity {
    let item = engine.defs().new_item(kind, count);
    engine.spawn_with_id((Position::primary(x, y), item))
}

fn mark(engine: &mut GameEngine, a: (u16, u16), b: (u16, u16), filter: StockpileFilter) {
    let (a, b) = (Position::primary(a.0, a.1), Position::primary(b.0, b.1));
    assert!(engine.mark_stockpile(a, b, Some(filter)) > 0);
}

fn lies_at(engine: &GameEngine, item: Entity) -> Option<(u16, u16)> {
    engine.ecs.get::<Position>(item).map(|p| p.xy())
}

#[test]
fn idle_crew_tidy_into_the_unit_and_onto_the_floor_after_the_blueprint() {
    let (mut engine, who) = room();
    // A storage unit for materials at (8, 2); floor for anything below it.
    let map = &mut engine.base_level_mut().tile_map;
    map.set_tile(8, 2, TileKind::Storage).unwrap();
    crate::game::storage::spawn_units(&mut engine.ecs);
    mark(&mut engine, (8, 2), (8, 2), StockpileFilter::Materials);
    mark(&mut engine, (7, 7), (8, 8), StockpileFilter::All);
    let steel = loose(&mut engine, STEEL, 3, (4, 4));
    let ration = loose(&mut engine, RATION, 2, (5, 4));
    blueprint(&mut engine, (3, 6), wall());
    engine.tick();
    let first = job(&engine, who).expect("a job").job;
    assert!(
        matches!(first, JobKind::HaulToBlueprint { .. }),
        "the blueprint first: {first:?}"
    );
    let unit = crate::game::storage::unit_at(&engine.ecs, Position::primary(8, 2)).unwrap();
    let tidy = |e: &mut GameEngine| {
        let ration_at = lies_at(e, ration);
        tile(e, 3, 6) == TileKind::Wall
            && contents(&e.ecs, unit).contains(&steel)
            && ration_at.is_some_and(|(x, y)| (7..=8).contains(&x) && (7..=8).contains(&y))
    };
    assert!(until(&mut engine, 3000, tidy), "built, and all put away");
    assert_eq!(count(&engine, steel), Some(2), "one went into the wall");
    assert!(claims(&mut engine).is_empty(), "nobody's any more");
    engine.tick();
    assert_eq!(job(&engine, who), None, "nothing left to tidy");
}

#[test]
fn two_haulers_never_go_for_one_stack() {
    let (mut engine, a) = room();
    let b = worker(&mut engine, 2, 3);
    mark(&mut engine, (8, 8), (8, 8), StockpileFilter::All);
    let steel = loose(&mut engine, STEEL, 2, (5, 5));
    let id = engine.ecs.get::<PersistId>(steel).unwrap().0;
    let named = |e: &GameEngine| {
        [a, b]
            .iter()
            .filter_map(|&w| job(e, w))
            .filter(|j| matches!(j.job, JobKind::HaulToStockpile { item, .. } if item == id))
            .count()
    };
    engine.tick();
    assert_eq!(named(&engine), 1, "one of them goes");
    for _ in 0..600 {
        engine.tick();
        assert!(named(&engine) <= 1);
    }
    assert_eq!(lies_at(&engine, steel), Some((8, 8)));
}

#[test]
fn a_hung_bag_stays_on_its_stand_and_the_lying_stay_down() {
    let (mut engine, who) = room();
    mark(&mut engine, (8, 8), (8, 8), StockpileFilter::All);
    let map = &mut engine.base_level_mut().tile_map;
    map.set_tile(5, 5, TileKind::IvStand).unwrap();
    let bag = loose(&mut engine, 62, 1, (5, 5));
    for _ in 0..20 {
        engine.tick();
        assert_eq!(job(&engine, who), None);
    }
    assert_eq!(lies_at(&engine, bag), Some((5, 5)));
    // Someone lying down (at rest, or on a table) doesn't get up to tidy.
    loose(&mut engine, STEEL, 2, (6, 6));
    engine
        .ecs
        .entity_mut(who)
        .insert(crate::game::medical::Lying);
    engine.tick();
    assert_eq!(job(&engine, who), None);
    engine
        .ecs
        .entity_mut(who)
        .remove::<crate::game::medical::Lying>();
    engine.tick();
    assert!(job(&engine, who).is_some());
}

#[test]
fn someone_taking_the_stack_ends_the_haul() {
    let (mut engine, who) = room();
    mark(&mut engine, (8, 8), (8, 8), StockpileFilter::All);
    let steel = loose(&mut engine, STEEL, 2, (7, 2));
    engine.tick();
    assert!(job(&engine, who).is_some());
    // Picked up by someone else before the hauler gets there.
    let other = worker(&mut engine, 7, 3);
    engine.ecs.entity_mut(steel).remove::<Position>();
    let mut held = engine.ecs.get_mut::<Equipment>(other).unwrap();
    held.set(crate::game::equipment::EquipSlot::LeftHand, Some(steel));
    // Played, so they keep it.
    engine.set_player(other);
    let gone = |e: &mut GameEngine| job(e, who).is_none();
    assert!(until(&mut engine, 200, gone), "the job is let go of");
    assert!(claims(&mut engine).is_empty());
}

#[test]
fn a_save_keeps_the_stockpiles_and_the_hash() {
    let (mut engine, _) = room();
    let before = engine.canonical_hash();
    mark(&mut engine, (6, 6), (8, 8), StockpileFilter::Food);
    assert_ne!(
        engine.canonical_hash(),
        before,
        "stockpiles are in the hash"
    );
    let loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    let grid = crate::game::grid::GridId::PRIMARY;
    assert_eq!(loaded.stockpiles_on(grid, 0), engine.stockpiles_on(grid, 0));
    assert_eq!(loaded.stockpiles_on(grid, 0).len(), 9);
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
}

#[test]
fn an_ore_bin_is_emptied_and_a_storage_unit_is_not() {
    const IRON: u16 = 105;
    let (mut engine, _) = room();
    let map = &mut engine.base_level_mut().tile_map;
    map.set_tile(8, 2, TileKind::OreBin).unwrap();
    map.set_tile(8, 5, TileKind::Storage).unwrap();
    crate::game::storage::spawn_units(&mut engine.ecs);
    for y in [2, 5] {
        crate::game::storage::put_in(&mut engine.ecs, Position::primary(8, y), IRON, 60);
    }
    mark(&mut engine, (3, 7), (4, 8), StockpileFilter::All);
    let held = |e: &GameEngine, y| {
        let unit = crate::game::storage::unit_at(&e.ecs, Position::primary(8, y)).unwrap();
        contents(&e.ecs, unit).len()
    };
    let emptied = |e: &mut GameEngine| held(e, 2) == 0;
    assert!(until(&mut engine, 3000, emptied), "the bin is emptied");
    for _ in 0..300 {
        engine.tick();
    }
    assert_eq!(held(&engine, 5), 1, "what is stored stays");
    let piles = crate::game::read::with_both::<Item, Position>(&engine.ecs);
    let there = piles.filter(|(_, i, at)| i.item_type_id == IRON && at.x <= 4 && at.y >= 7);
    assert_eq!(there.map(|(_, i, _)| i.stack_count).sum::<u16>(), 60);
}
