//! Tests of laying and taking up subfloor things.

use super::*;
use crate::game::building::plain;
use crate::game::world::TileKind;

fn defs() -> &'static Defs {
    Defs::builtin()
}

/// A 3x3 floor map with a bare subfloor at (1, 1).
fn bare_subfloor() -> TileMap {
    let mut map = TileMap::new(3, 3);
    map.set_tile(1, 1, TileKind::Subfloor).unwrap();
    map.set_subfloor(1, 1, true).unwrap();
    map
}

#[test]
fn cable_is_offered_on_bare_subfloor_only() {
    let map = bare_subfloor();
    assert_eq!(
        options(defs(), &map, 1, 1),
        SubfloorKind::ALL.map(SiteAction::Lay)
    );
    assert!(options(defs(), &map, 0, 0).is_empty(), "a floor plate");
    assert!(options(defs(), &map, 9, 9).is_empty(), "off the map");
}

/// A plan can lay and take up beneath whatever covers a subfloor, but not
/// where there is none, nor twice.
#[test]
fn plans_reach_under_what_covers_a_subfloor() {
    use SiteAction::{Lay, TakeUp};
    let mut map = bare_subfloor();
    let can = |map: &TileMap, action| under_cover(map, 1, 1, action);
    let (lay, take_up) = (Lay(SubfloorKind::Cable2), TakeUp(SubfloorKind::Cable2));
    assert!(!can(&map, lay), "bare: offered there anyway");
    for cover in [TileKind::Floor, TileKind::Wall] {
        map.set_tile(1, 1, cover).unwrap();
        assert!(can(&map, lay) && !can(&map, take_up), "{cover:?}");
        finish(defs(), &mut map, 1, 1, lay, &Default::default());
        assert!(!can(&map, lay) && can(&map, take_up), "{cover:?}");
        finish(defs(), &mut map, 1, 1, take_up, &Default::default());
    }
    map.set_subfloor(1, 1, false).unwrap();
    assert!(!can(&map, lay), "no subfloor");
}

/// Free crew lay a planned run under the floor and the wall it goes
/// through, which both stay.
#[test]
fn crew_lay_a_run_under_a_floor_and_a_wall() {
    use crate::game::world::Position;
    let mut engine = crate::game::GameEngine::new_demo_scene();
    engine.release_player();
    let (from, to) = (Position::primary(74, 91), Position::primary(74, 94));
    let tiles: Vec<_> = (91..=94).map(|y| engine.tile_map().tile(74, y)).collect();
    assert!(tiles.contains(&Some(TileKind::Wall)) && tiles.contains(&Some(TileKind::Floor)));
    let run = SiteAction::Lay(SubfloorKind::Cable3);
    assert_eq!(engine.place_line(from, to, run, None, &[]), 4);
    let laid = |engine: &crate::game::GameEngine| {
        (91..=94).all(|y| engine.tile_map().laid(74, y).contains(SubfloorKind::Cable3))
    };
    let done = (0..6000).any(|_| {
        engine.tick();
        laid(&engine)
    });
    assert!(done, "all of it laid");
    let after: Vec<_> = (91..=94).map(|y| engine.tile_map().tile(74, y)).collect();
    assert_eq!(after, tiles);
}

#[test]
fn a_laid_cable_offers_taking_it_up() {
    let mut map = bare_subfloor();
    let refund = finish(
        defs(),
        &mut map,
        1,
        1,
        SiteAction::Lay(SubfloorKind::Cable),
        &Default::default(),
    );
    assert!(refund.is_empty());
    assert!(map.laid(1, 1).contains(SubfloorKind::Cable));
    assert_eq!(
        options(defs(), &map, 1, 1),
        vec![
            SiteAction::Lay(SubfloorKind::Pipe1),
            SiteAction::Lay(SubfloorKind::Pipe2),
            SiteAction::Lay(SubfloorKind::Pipe3),
            SiteAction::Lay(SubfloorKind::Pipe4),
            SiteAction::Lay(SubfloorKind::Pipe5),
            SiteAction::TakeUp(SubfloorKind::Cable),
            SiteAction::Lay(SubfloorKind::Cable2),
            SiteAction::Lay(SubfloorKind::Cable3),
            SiteAction::Lay(SubfloorKind::Wire1),
            SiteAction::Lay(SubfloorKind::Wire2),
            SiteAction::Lay(SubfloorKind::Wire3)
        ]
    );
}

#[test]
fn a_subfloor_with_a_cable_comes_up_with_it_and_gives_both_back() {
    use crate::game::construction::{deconstruct, site_options};
    let mut map = bare_subfloor();
    map.lay(1, 1, SubfloorKind::Cable).unwrap();
    // The floor over it comes up alone, keeping the cable.
    map.set_tile(1, 1, TileKind::Floor).unwrap();
    assert_eq!(
        deconstruct(defs(), &mut map, 1, 1, None).refund,
        plain(&[(4, 1)])
    );
    assert!(map.laid(1, 1).contains(SubfloorKind::Cable));
    assert!(site_options(defs(), &map, 1, 1).contains(&SiteAction::Deconstruct));
    let refund = deconstruct(defs(), &mut map, 1, 1, None).refund;
    assert_eq!(
        refund,
        plain(&[(4, 1), (5, 1)]),
        "the subfloor and the cable"
    );
    assert!(map.laid(1, 1).is_empty());
}

#[test]
fn taking_up_refunds_the_cost() {
    let mut map = bare_subfloor();
    map.lay(1, 1, SubfloorKind::Cable).unwrap();
    let refund = finish(
        defs(),
        &mut map,
        1,
        1,
        SiteAction::TakeUp(SubfloorKind::Cable),
        &Default::default(),
    );
    assert_eq!(refund, plain(&[(5, 1)]));
    assert!(map.laid(1, 1).is_empty());
    // Nothing left to take up: nothing comes back.
    let again = finish(
        defs(),
        &mut map,
        1,
        1,
        SiteAction::TakeUp(SubfloorKind::Cable),
        &Default::default(),
    );
    assert!(again.is_empty());
}

#[test]
fn a_cable_under_a_floor_plate_stays_hidden_from_the_menu() {
    let mut map = TileMap::new(3, 3);
    map.set_subfloor(1, 1, true).unwrap();
    map.lay(1, 1, SubfloorKind::Cable).unwrap();
    assert!(options(defs(), &map, 1, 1).is_empty());
}

#[test]
fn clearing_takes_up_only_what_lies_without_a_subfloor() {
    let mut map = bare_subfloor();
    map.lay(1, 1, SubfloorKind::Cable).unwrap();
    assert!(
        clear_if_bare(defs(), &mut map, 1, 1).is_empty(),
        "subfloor there"
    );
    map.set_subfloor(1, 1, false).unwrap();
    assert_eq!(clear_if_bare(defs(), &mut map, 1, 1), plain(&[(5, 1)]));
    assert!(map.laid(1, 1).is_empty());
}
