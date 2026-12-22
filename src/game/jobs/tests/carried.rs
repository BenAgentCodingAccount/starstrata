//! Tests of what free crew do with the materials in their hands: to a
//! blueprint first, else to a stockpile, else down.

use super::*;
use crate::game::storage::stockpile::StockpileFilter;

const WRENCH: u16 = 1;
const PARTS: u16 = 6;

/// Put `count` of `kind` in `who`'s hands.
fn give(engine: &mut GameEngine, who: Entity, kind: u16, count: u16) {
    let at = *engine.ecs.get::<Position>(who).unwrap();
    crate::game::equipment::stock::hand(&mut engine.ecs, who, at, kind, count);
    assert_eq!(held(engine, who, kind), count);
}

fn pile(engine: &mut GameEngine, (x, y): (u16, u16)) {
    let at = Position::primary(x, y);
    let marked = engine.mark_stockpile(at, at, Some(StockpileFilter::Materials));
    assert_eq!(marked, 1);
}

/// How many of `kind` lie at `(x, y)`.
fn lying(engine: &mut GameEngine, kind: u16, (x, y): (u16, u16)) -> u16 {
    let mut q = engine.ecs.query::<(&Item, &Position)>();
    q.iter(&engine.ecs)
        .filter(|(i, p)| i.item_type_id == kind && **p == Position::primary(x, y))
        .map(|(i, _)| i.stack_count)
        .sum()
}

#[test]
fn what_a_wall_gave_back_goes_into_the_next_wall_then_to_the_stockpile() {
    let (mut engine, who) = room();
    engine
        .base_level_mut()
        .tile_map
        .set_tile(4, 4, TileKind::Wall)
        .unwrap();
    blueprint(&mut engine, (4, 4), SiteAction::Deconstruct);
    let down = |e: &mut GameEngine| tile(e, 4, 4) != TileKind::Wall;
    assert!(until(&mut engine, 1500, down), "taken down");
    let got = held(&engine, who, STEEL);
    assert!(got > 0, "the steel is in hand");
    // A blueprint and a stockpile both want it: the blueprint first. There
    // is no other steel.
    pile(&mut engine, (8, 8));
    blueprint(&mut engine, (3, 6), wall());
    engine.tick();
    let first = job(&engine, who).expect("off at once");
    assert!(matches!(first.job, JobKind::HaulToBlueprint { .. }));
    assert_eq!(first.stage, JobStage::Deliver);
    let up = |e: &mut GameEngine| tile(e, 3, 6) == TileKind::Wall;
    assert!(until(&mut engine, 1500, up), "built from it");
    // What was over ends up on the stockpile.
    let over = got - 1;
    let away = |e: &mut GameEngine| lying(e, STEEL, (8, 8)) == over;
    assert!(until(&mut engine, 600, away));
    assert_eq!(held(&engine, who, STEEL), 0);
    assert!(claims(&mut engine).is_empty());
}

#[test]
fn materials_in_hand_go_to_the_stockpile_and_tools_stay() {
    let (mut engine, who) = room();
    pile(&mut engine, (8, 8));
    give(&mut engine, who, WRENCH, 1);
    give(&mut engine, who, STEEL, 7);
    engine.tick();
    let taken = job(&engine, who).expect("a job");
    assert!(matches!(taken.job, JobKind::HaulToStockpile { .. }));
    let away = |e: &mut GameEngine| lying(e, STEEL, (8, 8)) == 7;
    assert!(until(&mut engine, 600, away), "put away");
    assert_eq!(held(&engine, who, WRENCH), 1);
    engine.tick();
    assert_eq!(job(&engine, who), None);
}

#[test]
fn both_hands_are_emptied_into_a_storage_unit() {
    let (mut engine, who) = room();
    let stored = stored_steel(&mut engine, (7, 2), 1);
    pile(&mut engine, (7, 2));
    give(&mut engine, who, STEEL, 5);
    give(&mut engine, who, PARTS, 2);
    let empty = |e: &mut GameEngine| held(e, who, STEEL) + held(e, who, PARTS) == 0;
    assert!(until(&mut engine, 600, empty));
    assert!(claims(&mut engine).is_empty());
    let unit = crate::game::storage::unit_at(&engine.ecs, Position::primary(7, 2)).unwrap();
    let inside = engine.ecs.get::<Contents>(unit).unwrap().0.clone();
    assert!(inside.contains(&stored));
    let total: u16 = inside.iter().filter_map(|&i| count(&engine, i)).sum();
    assert_eq!(total, 1 + 5 + 2, "nothing lost");
}

#[test]
fn with_nowhere_to_take_it_they_put_it_down() {
    let (mut engine, who) = room();
    give(&mut engine, who, STEEL, 3);
    engine.tick();
    assert_eq!(held(&engine, who, STEEL), 0);
    assert_eq!(lying(&mut engine, STEEL, (2, 2)), 3);
}

#[test]
fn the_possessed_keep_what_they_hold() {
    let (mut engine, who) = room();
    pile(&mut engine, (8, 8));
    give(&mut engine, who, STEEL, 3);
    engine.set_player(who);
    for _ in 0..50 {
        engine.tick();
    }
    assert_eq!(held(&engine, who, STEEL), 3);
}
