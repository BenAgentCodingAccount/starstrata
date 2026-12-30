//! Tests of fire: catching, burning on oxygen, burning out (and what that
//! does to a blueprint), blasts, cooling, and the same fire saved or not.

use bevy_ecs::entity::Entity;

use super::{set_alight, Burning, ItemCondition};
use crate::game::atmosphere::{Atmosphere, Gas, ROOM_TEMPERATURE};
use crate::game::blueprint::{missing_materials, place_blueprint, Blueprint};
use crate::game::construction::{SiteAction, Structure};
use crate::game::defs::{BurnDef, ExplosionDef};
use crate::game::grid::Grids;
use crate::game::jobs::board::open_jobs;
use crate::game::jobs::JobKind;
use crate::game::medical::{BloodType, Body};
use crate::game::read::with;
use crate::game::test_support::*;
use crate::game::world::{Heading, Item, PersistId, Position, TileKind, TileMap};
use crate::game::GameEngine;

mod extinguish;
mod tiles;

const STEEL: u16 = 4;
const CABLE: u16 = 5;
const BOX: u16 = 19;
const TANK: u16 = 22;
const WRENCH: u16 = 1;

/// A 24 by 12 room of floor with good air, walled round, a window in the
/// top wall at x 10, nobody possessed.
fn room() -> GameEngine {
    let mut map = TileMap::filled(24, 12, TileKind::Floor);
    for x in 0..24 {
        map.set_tile(x, 0, TileKind::Wall).unwrap();
        map.set_tile(x, 11, TileKind::Wall).unwrap();
    }
    for y in 0..12 {
        map.set_tile(0, y, TileKind::Wall).unwrap();
        map.set_tile(23, y, TileKind::Wall).unwrap();
    }
    map.set_tile(10, 0, TileKind::Window).unwrap();
    let mut engine = GameEngine::new(map);
    let level = engine.base_level_mut();
    level.atmos = Atmosphere::new_filled(&level.tile_map);
    engine
}

/// Make [`TANK`] a tank of something that burns and then blows up: nothing in
/// the game does yet, the rules are there for what will.
fn with_a_volatile(engine: &mut GameEngine) {
    let mut defs = engine.defs().clone();
    let tank = defs.items.iter_mut().find(|d| d.id == TANK).unwrap();
    tank.burns = Some(BurnDef {
        ignite_temp: 52_000,
        burn_ticks: 40,
        heat: 6_000,
        oxygen: 1_800,
    });
    tank.explodes = Some(ExplosionDef {
        radius: 3,
        damage: 120,
        demolition_pct: 200,
        heat: 30_000,
    });
    engine.ecs.insert_resource(defs);
}

fn drop_item(engine: &mut GameEngine, kind: u16, (x, y): (u16, u16)) -> Entity {
    let item = engine.defs().new_item(kind, 1);
    engine.spawn_with_id((Position::primary(x, y), item))
}

fn atmos(engine: &mut GameEngine) -> &mut Atmosphere {
    &mut engine.base_level_mut().atmos
}

fn temperature(engine: &mut GameEngine, (x, y): (u16, u16)) -> u32 {
    atmos(engine).mix(x, y).temperature
}

fn ticks(engine: &mut GameEngine, n: u32) {
    for _ in 0..n {
        engine.tick();
    }
}

fn exists(engine: &GameEngine, item: Entity) -> bool {
    engine.ecs.get::<Item>(item).is_some()
}

fn tile(engine: &mut GameEngine, (x, y): (u16, u16)) -> Option<TileKind> {
    engine.base_level_mut().tile_map.tile(x, y)
}

#[test]
fn hot_air_with_oxygen_sets_a_box_alight_and_it_burns_away() {
    let mut engine = room();
    let item = drop_item(&mut engine, BOX, (5, 5));
    let o2 = atmos(&mut engine).mix(5, 5).amounts[Gas::O2.index()];
    engine.tick();
    assert!(engine.ecs.get::<Burning>(item).is_none(), "room air");
    atmos(&mut engine).add_heat(5, 5, 60_000);
    engine.tick();
    assert!(engine.ecs.get::<Burning>(item).is_some(), "caught");
    let burn = engine.defs().burns(BOX).unwrap();
    ticks(&mut engine, 20);
    let mix = atmos(&mut engine).mix(5, 5);
    assert!(
        mix.temperature > ROOM_TEMPERATURE + 10_000,
        "warms its tile"
    );
    assert!(mix.amounts[Gas::CO2.index()] > 0, "makes carbon dioxide");
    assert!(mix.amounts[Gas::O2.index()] < o2, "uses oxygen");
    ticks(&mut engine, u32::from(burn.burn_ticks));
    assert!(!exists(&engine, item), "burnt away");
}

#[test]
fn a_fire_needs_oxygen() {
    // Hot nitrogen sets nothing alight.
    let mut engine = room();
    let item = drop_item(&mut engine, BOX, (5, 5));
    for y in 1..11 {
        for x in 1..23 {
            let a = atmos(&mut engine);
            let o2 = a.mix(x, y).amounts[Gas::O2.index()];
            a.convert_gas(x, y, Gas::O2, Gas::N2, o2);
        }
    }
    atmos(&mut engine).add_heat(5, 5, 60_000);
    ticks(&mut engine, 5);
    assert!(engine.ecs.get::<Burning>(item).is_none());

    // One alight goes out when the oxygen goes, and keeps what it lost.
    let mut engine = room();
    let item = drop_item(&mut engine, BOX, (5, 5));
    set_alight(&mut engine.ecs, item);
    ticks(&mut engine, 10);
    let left = engine.ecs.get::<ItemCondition>(item).unwrap().burn_left;
    for y in 1..11 {
        for x in 1..23 {
            let a = atmos(&mut engine);
            let o2 = a.mix(x, y).amounts[Gas::O2.index()];
            a.convert_gas(x, y, Gas::O2, Gas::N2, o2);
        }
    }
    ticks(&mut engine, 5);
    assert!(engine.ecs.get::<Burning>(item).is_none(), "out");
    assert!(exists(&engine, item));
    let now = engine.ecs.get::<ItemCondition>(item).unwrap().burn_left;
    assert!(now < engine.defs().burns(BOX).unwrap().burn_ticks);
    assert!(now <= left);
}

#[test]
fn only_what_burns_catches_and_only_lying_loose() {
    let mut engine = room();
    let wrench = drop_item(&mut engine, WRENCH, (5, 5));
    let boxed = drop_item(&mut engine, BOX, (5, 5));
    // A jumpsuit inside the box is kept out of the fire until the box
    // burns away, then lies on the tile.
    let suit = engine.defs().new_item(7, 1);
    let suit = engine.spawn_with_id(suit);
    engine
        .ecs
        .entity_mut(boxed)
        .insert(crate::game::equipment::Contents(vec![suit]));
    atmos(&mut engine).add_heat(5, 5, 60_000);
    engine.tick();
    assert!(engine.ecs.get::<Burning>(wrench).is_none());
    assert!(engine.ecs.get::<Burning>(suit).is_none());
    assert!(engine.ecs.get::<Burning>(boxed).is_some());
    let n = u32::from(engine.defs().burns(BOX).unwrap().burn_ticks);
    ticks(&mut engine, n);
    assert!(!exists(&engine, boxed));
    assert_eq!(
        engine.ecs.get::<Position>(suit),
        Some(&Position::primary(5, 5)),
        "spilled"
    );
    assert!(exists(&engine, wrench));
}

#[test]
fn a_staged_stack_that_burns_is_needed_again_and_hauled_again() {
    let mut engine = room();
    let bp = {
        let grids = std::mem::take(engine.grids_mut());
        let at = Position::primary(5, 5);
        let bp = place_blueprint(
            &mut engine.ecs,
            &grids,
            at,
            SiteAction::Build(Structure::Lamp),
            true,
        );
        *engine.grids_mut() = grids;
        bp.unwrap()
    };
    let owner = engine.ecs.get::<PersistId>(bp).unwrap().0;
    let cable = drop_item(&mut engine, CABLE, (5, 5));
    assert!(crate::game::reservations::reserve(
        &mut engine.ecs,
        cable,
        owner,
        None
    ));
    // More cable far off, to fetch.
    let spare = engine.defs().new_item(CABLE, 5);
    engine.spawn_with_id((Position::primary(21, 9), spare));
    assert_eq!(missing_materials(&engine.ecs, bp), vec![(STEEL, 1)]);
    set_alight(&mut engine.ecs, cable);
    let n = u32::from(engine.defs().burns(CABLE).unwrap().burn_ticks);
    ticks(&mut engine, n);
    assert!(!exists(&engine, cable));
    assert_eq!(
        missing_materials(&engine.ecs, bp),
        vec![(STEEL, 1), (CABLE, 1)]
    );
    let grids = std::mem::take(engine.grids_mut());
    let jobs = open_jobs(&engine.ecs, &grids);
    *engine.grids_mut() = grids;
    assert!(
        jobs.iter().any(|j| matches!(
            j,
            JobKind::HaulToBlueprint {
                item_type: CABLE,
                ..
            }
        )),
        "{jobs:?}"
    );
}

#[test]
fn what_explodes_burns_through_and_blows_out_the_window_which_is_planned_again() {
    let mut engine = room();
    with_a_volatile(&mut engine);
    let fuel = drop_item(&mut engine, TANK, (10, 1));
    spawn_crew_at(&mut engine, 12, 2);
    let near = crew_entity_at(&mut engine, 12, 2).unwrap();
    spawn_crew_at(&mut engine, 20, 5);
    let far = crew_entity_at(&mut engine, 20, 5).unwrap();
    for who in [near, far] {
        engine
            .ecs
            .entity_mut(who)
            .insert(Body::whole(BloodType::default()));
    }
    set_alight(&mut engine.ecs, fuel);
    let burn = engine.defs().burns(TANK).unwrap();
    ticks(&mut engine, u32::from(burn.burn_ticks) - 1);
    assert_eq!(tile(&mut engine, (10, 0)), Some(TileKind::Window));
    engine.tick();
    assert!(!exists(&engine, fuel));
    assert_ne!(
        tile(&mut engine, (10, 0)),
        Some(TileKind::Window),
        "blown out"
    );
    assert_eq!(
        tile(&mut engine, (9, 0)),
        Some(TileKind::Wall),
        "walls hold"
    );
    let planned = with::<Blueprint>(&engine.ecs)
        .filter_map(|(e, _)| e.get::<Position>().copied())
        .any(|p| p.xy() == (10, 0));
    assert!(planned, "the player's grid plans it again");
    let damage = |e: &GameEngine, who| e.ecs.get::<Body>(who).unwrap().damage();
    assert!(damage(&engine, near) > 0, "hurt nearby");
    assert_eq!(damage(&engine, far), 0, "out of reach");
}

#[test]
fn a_blast_hurts_nobody_behind_a_wall() {
    let mut engine = room();
    for y in 1..11 {
        engine
            .base_level_mut()
            .tile_map
            .set_tile(12, y, TileKind::Wall)
            .unwrap();
    }
    spawn_crew_at(&mut engine, 13, 5);
    let behind = crew_entity_at(&mut engine, 13, 5).unwrap();
    engine
        .ecs
        .entity_mut(behind)
        .insert(Body::whole(BloodType::default()));
    with_a_volatile(&mut engine);
    let blast = engine.defs().explodes(TANK).unwrap();
    let grids: &mut Grids = &mut std::mem::take(engine.grids_mut());
    super::explode_at(&mut engine.ecs, grids, Position::primary(11, 5), blast);
    *engine.grids_mut() = std::mem::take(grids);
    assert_eq!(engine.ecs.get::<Body>(behind).unwrap().damage(), 0);
}

#[test]
fn a_hot_room_cools_toward_room_temperature() {
    let mut engine = room();
    atmos(&mut engine).add_heat(5, 5, 50_000);
    engine.tick();
    let hot = temperature(&mut engine, (5, 5));
    ticks(&mut engine, 1200);
    let now = temperature(&mut engine, (5, 5));
    assert!(now < hot);
    assert!(now < ROOM_TEMPERATURE + 300, "{now}");
}

#[test]
fn a_fire_goes_the_same_saved_or_not() {
    let start = || {
        let mut engine = room();
        for (i, x) in (4..9).enumerate() {
            drop_item(&mut engine, if i % 2 == 0 { BOX } else { 7 }, (x, 5));
        }
        drop_item(&mut engine, BOX, (9, 5));
        let first = drop_item(&mut engine, BOX, (3, 5));
        set_alight(&mut engine.ecs, first);
        engine
    };
    let (mut a, mut b) = (start(), start());
    ticks(&mut a, 60);
    ticks(&mut b, 60);
    assert_eq!(a.canonical_hash(), b.canonical_hash());
    let mut loaded = GameEngine::from_sim_state(&a.sim_state()).unwrap();
    for _ in 0..400 {
        a.tick();
        loaded.tick();
    }
    assert_eq!(a.canonical_hash(), loaded.canonical_hash());
}

#[test]
fn flames_light_what_burns_on_the_same_tile_but_not_far_off() {
    let mut engine = room();
    let first = drop_item(&mut engine, BOX, (5, 5));
    let touching = drop_item(&mut engine, BOX, (5, 5));
    let far = drop_item(&mut engine, BOX, (8, 5));
    set_alight(&mut engine.ecs, first);
    ticks(&mut engine, 2);
    assert!(engine.ecs.get::<Burning>(touching).is_some());
    ticks(&mut engine, 100);
    assert!(
        engine.ecs.get::<Burning>(far).is_none(),
        "a box's heat doesn't reach"
    );
}
