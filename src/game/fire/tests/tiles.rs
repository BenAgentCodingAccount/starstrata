//! Tests of fires on tiles: furniture, crops, sparks, spreading, causes.

use super::super::tiles::{fire_at, kindle, TileFire};
use super::*;
use crate::game::attack::Attack;
use crate::game::farming::{Plant, Tray};
use crate::game::medical::DamageKind;
use crate::game::schedule::with_grids;
use crate::game::structure_damage::hit_tile;
use crate::game::view::AlertKind;

fn put(engine: &mut GameEngine, at: &[(u16, u16)], kind: TileKind) {
    for &(x, y) in at {
        engine
            .base_level_mut()
            .tile_map
            .set_tile(x, y, kind)
            .unwrap();
    }
}

fn light(engine: &mut GameEngine, (x, y): (u16, u16), sparks: bool) -> bool {
    let at = Position::primary(x, y);
    with_grids(&mut engine.ecs, |world, grids| {
        kindle(world, grids, at, sparks)
    })
}

fn burns(engine: &GameEngine, (x, y): (u16, u16)) -> bool {
    fire_at(&engine.ecs, Position::primary(x, y)).is_some()
}

#[test]
fn a_bunk_burns_through_and_is_planned_anew() {
    let mut engine = room();
    // Someone to see it, a way off.
    spawn_crew_at(&mut engine, 20, 9);
    put(&mut engine, &[(5, 5)], TileKind::Bunk);
    assert!(!light(&mut engine, (8, 5), false), "bare floor");
    assert!(light(&mut engine, (5, 5), false));
    assert!(!light(&mut engine, (5, 5), false), "once");
    let alerts = engine.alerts();
    assert!(alerts.iter().any(|a| a.kind == AlertKind::Fire));
    let whole = engine.defs().tile(TileKind::Bunk).burns.unwrap();
    ticks(&mut engine, u32::from(whole.burn_ticks) + 1);
    assert!(!burns(&engine, (5, 5)));
    assert_ne!(tile(&mut engine, (5, 5)), Some(TileKind::Bunk));
    let plans = with::<Blueprint>(&engine.ecs).count();
    let sites = with::<crate::game::construction::ConstructionSite>(&engine.ecs).count();
    assert_eq!(plans + sites, 1, "to be built again");
}

#[test]
fn it_spreads_from_bunk_to_bunk_but_not_through_a_wall() {
    let mut engine = room();
    let row = [(3, 5), (5, 5), (7, 5)];
    put(&mut engine, &row, TileKind::Bunk);
    let wall: Vec<(u16, u16)> = (1..11).map(|y| (9, y)).collect();
    put(&mut engine, &wall, TileKind::Wall);
    put(&mut engine, &[(10, 5), (11, 5)], TileKind::Bunk);
    light(&mut engine, (3, 5), false);
    let mut reached = false;
    for _ in 0..2500 {
        engine.tick();
        reached |= burns(&engine, (7, 5)) || tile(&mut engine, (7, 5)) != Some(TileKind::Bunk);
        assert!(!burns(&engine, (10, 5)));
    }
    assert!(reached);
}

#[test]
fn a_crop_burns_and_its_tray_stays() {
    let mut engine = room();
    put(&mut engine, &[(5, 5)], TileKind::Hydroponics);
    assert!(!light(&mut engine, (5, 5), false), "nothing in it");
    let tray = Tray {
        plant: Some(Plant::new(1)),
        ..Tray::default()
    };
    engine.base_level_mut().trays.insert((5, 5), tray);
    assert!(light(&mut engine, (5, 5), false));
    ticks(&mut engine, 600);
    assert_eq!(tile(&mut engine, (5, 5)), Some(TileKind::Hydroponics));
    assert!(engine.base_level_mut().trays[&(5, 5)].plant.is_none());
    assert!(!burns(&engine, (5, 5)));
}

#[test]
fn without_air_it_goes_out_and_nothing_catches() {
    let mut engine = room();
    put(&mut engine, &[(5, 5), (6, 5)], TileKind::Bunk);
    light(&mut engine, (5, 5), false);
    *atmos(&mut engine) = Atmosphere::new(24, 12);
    engine.tick();
    assert!(!burns(&engine, (5, 5)));
    assert!(!light(&mut engine, (6, 5), false));
    assert_eq!(tile(&mut engine, (5, 5)), Some(TileKind::Bunk));
}

#[test]
fn a_broken_machine_may_throw_sparks_that_light_what_is_near() {
    let mut fires = 0;
    let mut engine = room();
    for x in 2..12 {
        put(&mut engine, &[(x, 5)], TileKind::Fabricator);
        let at = Position::primary(x, 5);
        let attack = Attack::new(1_000_000, DamageKind::Brute);
        with_grids(&mut engine.ecs, |world, grids| {
            hit_tile(world, grids, at, attack)
        });
        fires += usize::from(burns(&engine, (x, 5)));
    }
    assert!((1..10).contains(&fires), "{fires}");
    let lit = with::<TileFire>(&engine.ecs).all(|(_, f)| f.sparks);
    assert!(lit);
}

#[test]
fn a_burning_room_goes_on_the_same_after_a_save() {
    let mut engine = room();
    let row = [(3, 5), (5, 5), (7, 5), (9, 5)];
    put(&mut engine, &row, TileKind::Bunk);
    light(&mut engine, (3, 5), false);
    ticks(&mut engine, 150);
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    ticks(&mut engine, 500);
    ticks(&mut loaded, 500);
    assert_eq!(engine.canonical_hash(), loaded.canonical_hash());
}
