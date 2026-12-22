//! Storage units made and removed with their tiles, and the demo's stock.

use super::*;
use crate::game::demo_scene::STOCK;
use crate::game::engine::GameEngine;
use crate::game::equipment::carried::contents;
use crate::game::world::{Item, PersistId};

#[test]
fn every_demo_storage_tile_has_one_unit() {
    let engine = GameEngine::new_demo_scene();
    let w = &engine.ecs;
    let mut tiles = 0;
    for grid in w.resource::<Grids>().iter() {
        for (z, level) in grid.levels.iter() {
            let map = &level.tile_map;
            for y in 0..map.height() {
                for x in 0..map.width() {
                    let kind = map.tile(x, y);
                    if kind.is_some_and(|k| stores(w, Some(k))) {
                        tiles += 1;
                        let at = Position::new(grid.id, x, y, z);
                        assert!(unit_at(w, at).is_some(), "no unit at {at:?}");
                    }
                }
            }
        }
    }
    let units = read::with::<StorageUnit>(w).count();
    assert!(tiles > 0);
    assert_eq!(units, tiles, "one unit per storage tile");
}

#[test]
fn the_demo_storage_room_starts_stocked() {
    let engine = GameEngine::new_demo_scene();
    let w = &engine.ecs;
    for (i, (x, y, kind, count)) in STOCK.into_iter().enumerate() {
        let unit = unit_at(w, Position::primary(x, y)).expect("a unit");
        let held = contents(w, unit);
        // A unit named more than once holds its stacks in STOCK's order.
        let place = STOCK[..i].iter().filter(|s| (s.0, s.1) == (x, y)).count();
        let named = STOCK.iter().filter(|s| (s.0, s.1) == (x, y)).count();
        assert_eq!(held.len(), named);
        let item = w.get::<Item>(held[place]).unwrap();
        assert_eq!((item.item_type_id, item.stack_count), (kind, count));
        assert!(
            w.get::<Position>(held[place]).is_none(),
            "hidden in the unit"
        );
    }
}

#[test]
fn the_demo_build_is_the_same_every_time() {
    let a = GameEngine::new_demo_scene();
    let b = GameEngine::new_demo_scene();
    assert_eq!(a.canonical_hash(), b.canonical_hash());
    let ids = |e: &GameEngine| {
        let mut v: Vec<u64> = read::with::<StorageUnit>(&e.ecs)
            .filter_map(|(e, _)| e.get::<PersistId>().map(|p| p.0))
            .collect();
        v.sort_unstable();
        v
    };
    assert_eq!(ids(&a), ids(&b));
}

#[test]
fn sync_tile_makes_a_unit_once_and_a_removed_tile_drops_its_contents() {
    let mut engine = GameEngine::new_with_test_room();
    let at = Position::primary(3, 3);
    let w = &mut engine.ecs;
    sync_tile(
        w,
        at,
        Some(crate::game::storage::Stands(TileKind::Storage, Heading::S)),
    );
    let unit = unit_at(w, at).expect("made");
    sync_tile(
        w,
        at,
        Some(crate::game::storage::Stands(TileKind::Storage, Heading::S)),
    );
    assert_eq!(read::with::<StorageUnit>(w).count(), 1, "only once");
    let item = w.resource::<Defs>().new_item(2, 3);
    let food = spawn_with_id(w, item);
    w.entity_mut(unit).insert(Contents(vec![food]));
    sync_tile(
        w,
        at,
        Some(crate::game::storage::Stands(TileKind::Floor, Heading::S)),
    );
    assert!(unit_at(w, at).is_none(), "the unit goes with its tile");
    assert_eq!(w.get::<Position>(food), Some(&at), "its rations drop here");
}

#[test]
fn spawn_units_skips_tiles_that_have_one() {
    let mut engine = GameEngine::new_demo_scene();
    let before = read::with::<StorageUnit>(&engine.ecs).count();
    spawn_units(&mut engine.ecs);
    assert_eq!(read::with::<StorageUnit>(&engine.ecs).count(), before);
}

#[test]
fn a_loaded_unit_knows_the_tile_it_is_on() {
    let engine = GameEngine::new_demo_scene();
    let loaded = GameEngine::from_sim_state(&engine.sim_state()).expect("loads");
    let kinds = |e: &GameEngine| {
        let mut v: Vec<_> = read::with::<StorageUnit>(&e.ecs)
            .map(|(r, unit)| (r.get::<PersistId>().unwrap().0, unit.kind))
            .collect();
        v.sort_unstable_by_key(|&(id, _)| id);
        v
    };
    assert_eq!(kinds(&engine), kinds(&loaded));
    let recharger = |&(_, kind): &(u64, TileKind)| kind == TileKind::Recharger;
    assert!(kinds(&loaded).iter().any(recharger));
}
