//! Ice brought to a melter, melted into the green pipe and drawn from it.

use super::*;
use crate::game::atmosphere::Atmosphere;
use crate::game::equipment::Equipment;
use crate::game::pipes::{water, SetFitting, WATER_TANK};
use crate::game::read;
use crate::game::skills::Skills;
use crate::game::test_support::*;
use crate::game::world::{Decoration, Heading, SubfloorKind, SubfloorSet, TileMap};
use crate::game::GameEngine;

const ICE: u16 = 116;
const GREEN: SubfloorKind = SubfloorKind::Pipe2;
const AT: (u16, u16) = (6, 4);

/// A 12 x 12 room full of air: a melter at [`AT`] on a powered cable, green
/// pipe from under it east to (9, 4), and a tank at (10, 4).
fn room() -> GameEngine {
    let mut map = TileMap::filled(12, 12, TileKind::Floor);
    for i in 0..12 {
        for (x, y) in [(i, 0), (i, 11), (0, i), (11, i)] {
            map.set_tile(x, y, TileKind::Wall).unwrap();
        }
    }
    for x in 1..=10 {
        map.lay(x, 3, SubfloorKind::Cable).unwrap();
    }
    for x in 6..10 {
        map.lay(x, 4, GREEN).unwrap();
    }
    map.set_tile(AT.0, AT.1, TileKind::WaterMelter).unwrap();
    map.set_tile(10, 4, TileKind::WaterTank).unwrap();
    let mut engine = GameEngine::new(map);
    let level = engine.base_level_mut();
    level.atmos = Atmosphere::new_filled(&level.tile_map);
    engine.spawn_with_id((Position::primary(1, 2), Decoration { kind: 1 }));
    engine.tick();
    engine
}

fn run(engine: &mut GameEngine, ticks: u32) {
    (0..ticks).for_each(|_| engine.tick());
}

/// The water in the pipe at `(x, 4)`.
fn wet(engine: &GameEngine, x: u16) -> u64 {
    let pipes = &engine.grids().primary().pipes;
    pipes.net_at(0, (x, 4), 2).unwrap().water
}

/// Someone in front of the melter, facing it.
fn worker(engine: &mut GameEngine, (x, y): (u16, u16)) -> Entity {
    spawn_crew_at(engine, x, y);
    let who = crew_entity_at(engine, x, y).unwrap();
    let skilled = Skills([5; crate::game::defs::SKILL_COUNT]);
    let with = (Equipment::default(), skilled, Heading::N);
    engine.ecs.entity_mut(who).insert(with);
    who
}

#[test]
fn crew_bring_ice_and_it_melts_into_the_pipe() {
    let mut engine = room();
    worker(&mut engine, (3, 8));
    let ice = engine.defs().new_item(ICE, 10);
    engine.spawn_with_id((Position::primary(8, 8), ice));
    run(&mut engine, 1300);
    assert_eq!(wet(&engine, 7), 5000);
    assert!(engine.base_level().melters.is_empty());
}

#[test]
fn no_more_ice_is_wanted_once_half_full() {
    let mut engine = room();
    let wants = |engine: &GameEngine| short(engine.defs(), engine.grids());
    let at = Position::primary(AT.0, AT.1);
    assert_eq!(wants(&engine), [(at, ICE, 10)]);
    engine.grids_mut().primary_mut().pipes.nets[0].water = 10_040;
    assert_eq!(wants(&engine), []);
    let off = crate::game::world::TileState::Machine { on: false };
    let map = engine.tile_map_mut();
    map.set_state(AT.0, AT.1, off).unwrap();
    engine.grids_mut().primary_mut().pipes.nets[0].water = 0;
    engine.tick();
    assert_eq!(wants(&engine), [], "nor while it is off");
}

#[test]
fn a_melter_takes_ice_from_the_hand_and_nothing_else() {
    let mut engine = room();
    let who = worker(&mut engine, (AT.0, AT.1 + 1));
    let puts = |engine: &mut GameEngine, kind| {
        strip(engine, who);
        give(engine, who, kind, 12);
        let stack = read::with::<Item>(&engine.ecs)
            .find(|(_, i)| i.item_type_id == kind)
            .map(|(e, _)| e.id());
        with_grids(&mut engine.ecs, |world, grids| {
            stock_faced(world, grids, who, stack.unwrap())
        })
    };
    assert!(!puts(&mut engine, 4), "steel");
    assert!(puts(&mut engine, ICE));
    assert_eq!(held(&engine, who, ICE), 2, "it is full");
    assert_eq!(engine.base_level().melters[&AT], 5000);
}

#[test]
fn water_is_drawn_from_beside_and_goes_with_its_pipe() {
    let mut engine = room();
    let def = engine.defs().pipes.clone();
    let pipes = &mut engine.grids_mut().primary_mut().pipes;
    let all = pipes.nets[0].capacity(&def);
    assert_eq!(all, 4 * 20 + 20_000);
    pipes.nets[0].water = all;
    assert_eq!(water::draw(pipes, &def, 0, (8, 5), 80), 80, "beside it");
    assert_eq!(water::draw(pipes, &def, 0, (8, 7), 80), 0, "too far");
    pipes.nets[0].water = all;
    // Cut it: the tank keeps its own, and the cut tile's is lost.
    let map = engine.tile_map_mut();
    map.set_laid(8, 4, SubfloorSet::EMPTY).unwrap();
    engine.tick();
    assert_eq!((wet(&engine, 7), wet(&engine, 9)), (40, 20_020));
    let tank = engine
        .grids()
        .primary()
        .pipes
        .net_at(0, (10, 4), WATER_TANK);
    assert_eq!(tank.unwrap().water, 20_020);
}

#[test]
fn a_tank_likes_the_green_pipe_and_can_be_told_otherwise() {
    let mut engine = room();
    let map = engine.tile_map_mut();
    map.lay(9, 4, SubfloorKind::Pipe1).unwrap();
    engine.tick();
    let on = |engine: &GameEngine, layer| {
        let pipes = &engine.grids().primary().pipes;
        let net = pipes.net_at(0, (9, 4), layer).unwrap();
        net.nodes.iter().any(|n| n.layer == WATER_TANK)
    };
    assert!(on(&engine, 2) && !on(&engine, 1));
    engine.set_fitting(Position::primary(10, 4), SetFitting::From(Some(1)));
    engine.tick();
    assert!(on(&engine, 1) && !on(&engine, 2));
}

#[test]
fn ice_and_water_are_saved() {
    let mut engine = room();
    engine.base_level_mut().melters.insert(AT, 3000);
    run(&mut engine, 50);
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    assert!(wet(&engine, 7) > 0);
    run(&mut engine, 50);
    run(&mut loaded, 50);
    assert_eq!(engine.canonical_hash(), loaded.canonical_hash());
}
