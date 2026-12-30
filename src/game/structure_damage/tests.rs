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
        salvage: Vec::new(),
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
        ..Attack::new(1, DamageKind::Brute)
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
    assert_eq!(map.tile(SPOT.0, SPOT.1), Some(TileKind::BrokenWindow));
    assert_eq!(map.damage(SPOT.0, SPOT.1), 0);
    assert_eq!(lying(&mut engine, 94), 2, "shards");
    // What is left takes no more harm.
    assert_eq!(hit(&mut engine, BREACH), TileHit::Unbreakable);
}

#[test]
fn a_broken_window_is_a_breach_nothing_can_be_built_on() {
    let mut engine = room_with(TileKind::Window);
    let holds =
        |engine: &GameEngine| crate::game::atmosphere::holds_air(engine.tile_map(), SPOT.0, SPOT.1);
    assert!(engine.tile_map().is_blocked(SPOT.0, SPOT.1) && !holds(&engine));
    while !matches!(hit(&mut engine, BREACH), TileHit::Broken { .. }) {}
    assert!(!engine.tile_map().is_blocked(SPOT.0, SPOT.1) && holds(&engine));
    let defs = Defs::builtin();
    let options = |engine: &GameEngine| {
        crate::game::construction::site_options(defs, engine.tile_map(), SPOT.0, SPOT.1)
    };
    let options = options(&engine);
    assert!(matches!(
        options[..],
        [SiteAction::Repair(_), SiteAction::Deconstruct]
    ));
    let map = engine.tile_map_mut();
    let gone = crate::game::construction::deconstruct(defs, map, SPOT.0, SPOT.1, None);
    assert_eq!((gone.kind, gone.refund), (TileKind::Floor, vec![]));
}

#[test]
fn a_broken_recharger_stays_spills_what_it_held_and_is_remembered() {
    let mut engine = room_with(TileKind::Recharger);
    let at = Position::primary(SPOT.0, SPOT.1);
    let map = engine.tile_map_mut();
    map.set_heading(SPOT.0, SPOT.1, Heading::E).unwrap();
    crate::game::storage::sync_tile(
        &mut engine.ecs,
        at,
        Some(crate::game::storage::Stands(
            TileKind::Recharger,
            Heading::S,
        )),
    );
    let unit = crate::game::storage::unit_at(&engine.ecs, at).expect("a unit");
    let cell = Defs::builtin().new_item(89, 1);
    let cell = spawn_with_id(&mut engine.ecs, (cell,));
    engine
        .ecs
        .entity_mut(unit)
        .insert(crate::game::equipment::Contents(vec![cell]));
    while !matches!(hit(&mut engine, BREACH), TileHit::Broken { .. }) {}
    assert_eq!(crate::game::storage::unit_at(&engine.ecs, at), None);
    assert_eq!(lying(&mut engine, 89), 1, "it fell out");
    let map = engine.tile_map();
    assert_eq!(map.tile(SPOT.0, SPOT.1), Some(TileKind::BrokenMachine));
    let wreck = map.wreck(SPOT.0, SPOT.1).expect("a wreck");
    assert_eq!(
        (wreck.was, wreck.heading),
        (TileKind::Recharger, Heading::E)
    );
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
    let kept = engine.tile_map().material(SPOT.0, SPOT.1);
    assert!(kept.is_some(), "its frame is still a reinforced one's");
}

#[test]
fn a_broken_wall_leaves_its_debris_and_its_lights() {
    let mut engine = room_with(TileKind::Wall);
    let light = (SPOT.0, SPOT.1 + 1, Heading::N);
    engine
        .tile_map_mut()
        .set_fixture(light, Some(Fixture::new(FixtureKind::WALL_LIGHT)))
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

#[test]
fn a_slanted_wall_shot_away_is_planned_anew_as_slanted() {
    use crate::game::blueprint::Blueprint;
    use crate::game::world::{ShapeForm, TileShape};
    let shape = TileShape::new(ShapeForm::Slant, 2, false);
    let mut engine = room_with(TileKind::Wall);
    let map = engine.tile_map_mut();
    map.set_shape(SPOT.0, SPOT.1, Some(shape)).unwrap();
    while !matches!(hit(&mut engine, BREACH), TileHit::Broken { .. }) {}
    assert_eq!(engine.tile_map().shape(SPOT.0, SPOT.1), None);
    let mut plans = engine.ecs.query::<(&Position, &Blueprint)>();
    let at = Position::primary(SPOT.0, SPOT.1);
    let plan = plans.iter(&engine.ecs).find(|(p, _)| **p == at);
    assert_eq!(plan.unwrap().1.action.shape(), Some(shape));
}
