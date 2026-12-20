//! The damage rule on real tiles: thresholds, breaking and what is left.

use super::*;
use crate::game::construction::{ConstructionSite, SiteAction};
use crate::game::engine::GameEngine;
use crate::game::medical::DamageKind;
use crate::game::schedule::with_grids;
use crate::game::spawn_with_id;
use crate::game::test_support::engine_with_test_room;
use crate::game::world::{Fixture, FixtureKind, Heading, Item};

const SPOT: (u16, u16) = (3, 3);

/// A test room with a tile of `kind` at [`SPOT`].
fn room_with(kind: TileKind) -> GameEngine {
    let mut engine = engine_with_test_room();
    engine
        .tile_map_mut()
        .set_tile(SPOT.0, SPOT.1, kind)
        .unwrap();
    engine
}

fn hit(engine: &mut GameEngine, attack: Attack) -> TileHit {
    let at = Position::primary(SPOT.0, SPOT.1);
    with_grids(&mut engine.ecs, |w, g| hit_tile(w, g, at, attack))
}

/// Items of `kind` lying on [`SPOT`].
fn lying(engine: &mut GameEngine, kind: u16) -> u16 {
    let at = Position::primary(SPOT.0, SPOT.1);
    let mut query = engine.ecs.query::<(&Position, &Item)>();
    query
        .iter(&engine.ecs)
        .filter(|(p, i)| **p == at && i.item_type_id == kind)
        .map(|(_, i)| i.stack_count)
        .sum()
}

const ROUND: Attack = Attack::new(20, DamageKind::Brute);
const BREACH: Attack = Attack {
    demolition_pct: 1000,
    ..ROUND
};

#[test]
fn a_hit_must_pass_the_threshold_after_demolition_and_resistance() {
    let t = Toughness {
        integrity: 100,
        threshold: 20,
        resist: vec![(DamageKind::Burn, 50)],
        debris: Vec::new(),
    };
    let brute = |n| damage_against(&t, &Attack::new(n, DamageKind::Brute));
    assert_eq!(brute(20), 0, "at the threshold is nothing");
    assert_eq!(brute(21), 21, "above it, all of it counts");
    assert_eq!(damage_against(&t, &Attack::new(40, DamageKind::Burn)), 0);
    assert_eq!(damage_against(&t, &Attack::new(60, DamageKind::Burn)), 30);
    assert_eq!(damage_against(&t, &BREACH), 200);
    let most = Attack {
        damage: u32::MAX,
        demolition_pct: u32::MAX,
        kind: DamageKind::Brute,
    };
    assert_eq!(damage_against(&t, &most), u32::MAX, "no overflow");
}

#[test]
fn a_pistol_round_never_breaks_a_wall_but_breaks_a_window() {
    let mut engine = room_with(TileKind::Wall);
    for _ in 0..200 {
        assert_eq!(hit(&mut engine, ROUND), TileHit::Deflected);
    }
    assert!(engine.tile_map().damaged().is_empty());

    let mut engine = room_with(TileKind::Window);
    // A bare-handed knock never does.
    let knock = Attack::new(8, DamageKind::Brute);
    assert_eq!(hit(&mut engine, knock), TileHit::Deflected);
    for left in [80, 60, 40, 20] {
        assert_eq!(hit(&mut engine, ROUND), TileHit::Damaged { left });
    }
    let broken = TileHit::Broken {
        was: TileKind::Window,
    };
    assert_eq!(hit(&mut engine, ROUND), broken);
    let map = engine.tile_map();
    assert_ne!(map.tile(SPOT.0, SPOT.1), Some(TileKind::Window));
    assert_eq!(map.damage(SPOT.0, SPOT.1), 0);
}

#[test]
fn rounds_never_hurt_a_reinforced_window_and_a_breach_does() {
    let mut engine = room_with(TileKind::Window);
    let id = Defs::builtin().materials_for(TileKind::Window).next();
    let map = engine.tile_map_mut();
    map.set_material(SPOT.0, SPOT.1, id.map(|m| m.id)).unwrap();
    for _ in 0..200 {
        assert_eq!(hit(&mut engine, ROUND), TileHit::Deflected);
    }
    while !matches!(hit(&mut engine, BREACH), TileHit::Broken { .. }) {}
    assert!(engine.tile_map().materials().is_empty());
}

#[test]
fn a_broken_wall_leaves_its_debris_and_its_lights() {
    let mut engine = room_with(TileKind::Wall);
    let light = (SPOT.0, SPOT.1 + 1, Heading::N);
    engine
        .tile_map_mut()
        .set_fixture(light, Some(Fixture::new(FixtureKind::WallLight)))
        .unwrap();
    while !matches!(hit(&mut engine, BREACH), TileHit::Broken { .. }) {}
    assert!(engine.tile_map().fixtures().is_empty());
    // Two sheets of wall and the light's sheet and cable.
    assert_eq!(lying(&mut engine, 4), 3);
    assert_eq!(lying(&mut engine, 5), 1);
}

#[test]
fn a_site_on_a_broken_tile_goes_with_it() {
    let mut engine = room_with(TileKind::Wall);
    let at = Position::primary(SPOT.0, SPOT.1);
    let site = ConstructionSite {
        action: SiteAction::Deconstruct,
        progress: 5,
    };
    spawn_with_id(&mut engine.ecs, (at, site));
    while !matches!(hit(&mut engine, BREACH), TileHit::Broken { .. }) {}
    let mut sites = engine.ecs.query::<&ConstructionSite>();
    assert_eq!(sites.iter(&engine.ecs).count(), 0);
}

#[test]
fn floors_storage_and_missing_tiles_never_break() {
    for kind in [TileKind::Floor, TileKind::Storage] {
        let mut engine = room_with(kind);
        assert_eq!(hit(&mut engine, BREACH), TileHit::Unbreakable);
    }
    let mut engine = engine_with_test_room();
    let off = Position::primary(999, 999);
    let result = with_grids(&mut engine.ecs, |w, g| hit_tile(w, g, off, BREACH));
    assert_eq!(result, TileHit::Unbreakable);
}
