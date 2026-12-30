//! Tests of fabricators: crew making both recipes end to end, power, the
//! queue and what is kept, claims, and saves.

use super::*;
use crate::game::atmosphere::Atmosphere;
use crate::game::equipment::Equipment;
use crate::game::jobs::{JobAssignment, JobKind, FABRICATOR_OWNER};
use crate::game::read;
use crate::game::reservations::ReservedFor;
use crate::game::skills::Skills;
use crate::game::test_support::*;
use crate::game::world::{Decoration, SubfloorKind, TileMap};
use crate::game::GameEngine;

const STEEL: u16 = 4;
const CABLE: u16 = 5;
const COPPER: u16 = 148;
const PARTS: u16 = 6;
/// Recipes in `fabricator.ron`.
const COIL: u16 = 1;
const MACHINE_PARTS: u16 = 2;
/// The fabricator, facing south.
pub(super) const AT: (u16, u16) = (6, 4);
const FRONT: (u16, u16) = (6, 5);

/// A 12 x 12 room full of air with a fabricator at [`AT`] under a cable fed by
/// `reactors`, and nobody in it.
pub(super) fn room(reactors: u16) -> GameEngine {
    let mut map = TileMap::filled(12, 12, TileKind::Floor);
    for i in 0..12 {
        for (x, y) in [(i, 0), (i, 11), (0, i), (11, i)] {
            map.set_tile(x, y, TileKind::Wall).unwrap();
        }
    }
    for x in 1..=10 {
        map.lay(x, 3, SubfloorKind::Cable).unwrap();
    }
    map.set_tile(AT.0, AT.1, TileKind::Fabricator).unwrap();
    let mut engine = GameEngine::new(map);
    weaken_reactors(&mut engine);
    let level = engine.base_level_mut();
    level.atmos = Atmosphere::new_filled(&level.tile_map);
    for i in 0..reactors {
        engine.spawn_with_id((Position::primary(1 + 2 * i, 2), Decoration { kind: 1 }));
    }
    engine.tick();
    engine
}

pub(super) fn at() -> Position {
    Position::primary(AT.0, AT.1)
}

/// Someone at `(x, y)` who can carry, at `level` in everything.
pub(super) fn worker(engine: &mut GameEngine, (x, y): (u16, u16), level: u8) -> Entity {
    spawn_crew_at(engine, x, y);
    let who = crew_entity_at(engine, x, y).unwrap();
    let skills = Skills([level; crate::game::defs::SKILL_COUNT]);
    let kit = (Equipment::default(), skills);
    engine.ecs.entity_mut(who).insert(kit);
    who
}

pub(super) fn put(engine: &mut GameEngine, (x, y): (u16, u16), kind: u16, count: u16) {
    let item = engine.defs().new_item(kind, count);
    engine.spawn_with_id((Position::primary(x, y), item));
}

/// How many of `kind` there are, on the floor or carried.
pub(super) fn count(engine: &GameEngine, kind: u16) -> u16 {
    let stacks = read::with::<Item>(&engine.ecs).filter(|(_, i)| i.item_type_id == kind);
    stacks.map(|(_, i)| i.stack_count).sum()
}

/// How many of `kind` lie in front of the fabricator.
fn in_front(engine: &GameEngine, kind: u16) -> u16 {
    let front = Position::primary(FRONT.0, FRONT.1);
    let there = read::with::<Item>(&engine.ecs)
        .filter(|(e, i)| i.item_type_id == kind && e.get::<Position>() == Some(&front));
    there.map(|(_, i)| i.stack_count).sum()
}

pub(super) fn its(engine: &mut GameEngine) -> Fabricating {
    let found = engine.base_level_mut().fabricators.get(&AT);
    found.cloned().unwrap_or_default()
}

/// What is queued: which recipe, and how many runs.
pub(super) fn queue(engine: &mut GameEngine) -> Vec<(u16, u16)> {
    let queue = its(engine).queue.into_iter();
    queue.map(|o| (o.recipe, o.runs)).collect()
}

/// Tick until `done`, for at most `most` ticks.
pub(super) fn until(engine: &mut GameEngine, most: u32, done: impl Fn(&GameEngine) -> bool) {
    for _ in 0..most {
        if done(engine) {
            return;
        }
        engine.tick();
    }
    panic!("not done in {most} ticks");
}

fn claims(engine: &GameEngine) -> usize {
    let claimed = read::with::<ReservedFor>(&engine.ecs);
    claimed.filter(|(_, c)| c.owner == FABRICATOR_OWNER).count()
}

#[test]
fn crew_make_both_recipes_and_leave_them_in_front() {
    let mut engine = room(2);
    let who = worker(&mut engine, (2, 9), 5);
    put(&mut engine, (9, 9), STEEL, 9);
    put(&mut engine, (9, 8), COPPER, 1);
    put(&mut engine, (3, 8), CABLE, 5);
    engine.queue_fabrication(at(), COIL, 1);
    until(&mut engine, 600, |e| in_front(e, CABLE) == 5);
    assert_eq!((count(&engine, STEEL), count(&engine, CABLE)), (9, 10));
    assert_eq!(
        its(&mut engine),
        Fabricating::default(),
        "nothing left to do"
    );
    engine.queue_fabrication(at(), MACHINE_PARTS, 1);
    until(&mut engine, 900, |e| in_front(e, PARTS) == 1);
    assert_eq!((count(&engine, STEEL), count(&engine, CABLE)), (7, 8));
    let earned = engine.ecs.get::<skills::Practice>(who);
    assert!(earned.is_some(), "it taught them something");
    for _ in 0..100 {
        engine.tick();
    }
    assert_eq!(count(&engine, PARTS), 1, "one run was asked for");
    assert_eq!(claims(&engine), 0);
}

#[test]
fn without_power_it_takes_nothing_and_makes_nothing() {
    let mut engine = room(0);
    worker(&mut engine, (6, 8), 5);
    put(&mut engine, (4, 8), COPPER, 5);
    engine.queue_fabrication(at(), COIL, 1);
    for _ in 0..300 {
        engine.tick();
    }
    assert_eq!(count(&engine, COPPER), 5);
    assert_eq!(its(&mut engine).loaded, []);
    let said = status(engine.grids(), engine.defs(), at());
    assert_eq!(said, Some(Status::NoPower { recipe: COIL }));
}

#[test]
fn power_lost_half_way_pauses_the_run() {
    let mut engine = room(1);
    worker(&mut engine, (6, 5), 5);
    put(&mut engine, (6, 6), COPPER, 1);
    engine.queue_fabrication(at(), COIL, 1);
    let begun = |e: &GameEngine| {
        let level = level_of(e.grids(), at()).unwrap();
        level.fabricators.get(&AT).is_some_and(|f| f.done > 0)
    };
    until(&mut engine, 200, begun);
    let mut reactors = engine.ecs.query::<(Entity, &Decoration)>();
    let reactor = reactors.iter(&engine.ecs).next().unwrap().0;
    engine.ecs.despawn(reactor);
    engine.tick();
    let stopped = its(&mut engine);
    for _ in 0..200 {
        engine.tick();
    }
    assert_eq!(its(&mut engine), stopped, "it keeps what is in and done");
    assert_eq!(count(&engine, CABLE), 0);
    engine.spawn_with_id((Position::primary(1, 2), Decoration { kind: 1 }));
    until(&mut engine, 300, |e| in_front(e, CABLE) == 5);
}

#[test]
fn it_draws_the_recipes_power_while_it_makes_it() {
    // A reactor puts out 20: enough to idle, and for coils, not for parts.
    let mut engine = room(1);
    put(&mut engine, (2, 8), STEEL, 9);
    put(&mut engine, (4, 8), COPPER, 9);
    put(&mut engine, (3, 8), CABLE, 9);
    let demand = |e: &GameEngine| e.power_status().networks[0].demand;
    assert_eq!(demand(&engine), 2);
    engine.queue_fabrication(at(), COIL, 1);
    for _ in 0..=SUPPLY_LOOK_TICKS + 1 {
        engine.tick();
    }
    assert_eq!(demand(&engine), 16);
    engine.set_fabrication_runs(at(), 0, 0);
    engine.queue_fabrication(at(), MACHINE_PARTS, 1);
    for _ in 0..=SUPPLY_LOOK_TICKS + 2 {
        engine.tick();
    }
    let said = status(engine.grids(), engine.defs(), at());
    assert_eq!(
        said,
        Some(Status::NoPower {
            recipe: MACHINE_PARTS
        })
    );
}

#[test]
fn clearing_lets_go_of_what_is_on_its_way() {
    let mut engine = room(2);
    let who = worker(&mut engine, (10, 10), 5);
    put(&mut engine, (10, 9), COPPER, 5);
    engine.queue_fabrication(at(), COIL, 5);
    until(&mut engine, 100, |e| claims(e) == 1);
    engine.set_fabrication_runs(at(), 0, 0);
    engine.tick();
    engine.tick();
    assert_eq!(claims(&engine), 0);
    assert!(engine.ecs.get::<JobAssignment>(who).is_none());
    assert_eq!(count(&engine, COPPER), 5);
}

#[test]
fn clearing_gives_back_what_is_in_it() {
    let mut engine = room(2);
    worker(&mut engine, (6, 6), 5);
    put(&mut engine, (4, 6), STEEL, 2);
    // Parts take cable too, and there is none: it waits, half filled.
    engine.queue_fabrication(at(), MACHINE_PARTS, 1);
    until(&mut engine, 200, |e| count(e, STEEL) == 0);
    let said = status(engine.grids(), engine.defs(), at());
    let needs = Status::Needs {
        recipe: MACHINE_PARTS,
        ware: CABLE.into(),
        count: 2,
    };
    assert_eq!(said, Some(needs));
    engine.set_fabrication_runs(at(), 0, 0);
    engine.tick();
    assert_eq!(in_front(&engine, STEEL), 2);
    assert_eq!(its(&mut engine), Fabricating::default());
}

#[test]
fn a_kept_stock_is_made_up_and_no_more() {
    let mut engine = room(2);
    worker(&mut engine, (6, 6), 5);
    put(&mut engine, (4, 6), COPPER, 10);
    put(&mut engine, (3, 6), CABLE, 3);
    engine.keep_fabricated(at(), COIL, 12);
    until(&mut engine, 800, |e| count(e, CABLE) == 13);
    for _ in 0..300 {
        engine.tick();
    }
    assert_eq!((count(&engine, CABLE), count(&engine, COPPER)), (13, 8));
    // Some used up: it starts again.
    let cable = read::with::<Item>(&engine.ecs)
        .find(|(_, i)| i.item_type_id == CABLE && i.stack_count == 3)
        .map(|(e, _)| e.id());
    if let Some(cable) = cable {
        engine.ecs.despawn(cable);
        until(&mut engine, 400, |e| count(e, CABLE) == 15);
    }
}

#[test]
fn what_there_are_materials_for_goes_first() {
    let mut engine = room(2);
    worker(&mut engine, (6, 6), 5);
    put(&mut engine, (4, 6), COPPER, 1);
    engine.queue_fabrication(at(), MACHINE_PARTS, 1);
    engine.queue_fabrication(at(), COIL, 1);
    until(&mut engine, 400, |e| in_front(e, CABLE) == 5);
    assert_eq!(queue(&mut engine), [(MACHINE_PARTS, 1)]);
}

#[test]
fn the_unskilled_bring_things_and_leave_the_work() {
    let mut engine = room(2);
    let who = worker(&mut engine, (6, 6), 0);
    put(&mut engine, (4, 6), COPPER, 3);
    engine.queue_fabrication(at(), COIL, 1);
    until(&mut engine, 200, |e| is_ready(e.grids(), e.defs(), at()));
    for _ in 0..100 {
        engine.tick();
    }
    assert_eq!(its(&mut engine).done, 0);
    let work = JobKind::Fabricate {
        fabricator: at(),
        load: None,
    };
    let able = |e: &GameEngine| crate::game::jobs::can_take_job(&e.ecs, e.grids(), who, &work);
    assert!(!able(&engine));
    engine
        .ecs
        .entity_mut(who)
        .insert(Skills([1; crate::game::defs::SKILL_COUNT]));
    until(&mut engine, 300, |e| in_front(e, CABLE) == 5);
}

#[test]
fn broken_it_leaves_what_is_in_it() {
    let mut engine = room(2);
    let level = engine.base_level_mut();
    let half = Fabricating {
        making: Some(Run {
            recipe: MACHINE_PARTS,
            fill: vec![STEEL.into(), CABLE.into()],
            maker: Maker::Anyone,
            plan: None,
        }),
        loaded: vec![2, 0],
        ..Fabricating::default()
    };
    level.fabricators.insert(AT, half);
    level
        .tile_map
        .set_tile(AT.0, AT.1, TileKind::Floor)
        .unwrap();
    engine.tick();
    assert_eq!(count(&engine, STEEL), 2);
    assert!(engine.base_level_mut().fabricators.is_empty());
}

#[test]
fn orders_are_held_to_what_there_is() {
    let mut engine = room(1);
    engine.queue_fabrication(at(), 999, 1);
    engine.queue_fabrication(Position::primary(1, 1), COIL, 1);
    assert_eq!(its(&mut engine), Fabricating::default());
    for _ in 0..3 {
        engine.queue_fabrication(at(), COIL, 60);
    }
    assert_eq!(queue(&mut engine), [(COIL, MOST_RUNS)]);
    engine.keep_fabricated(at(), COIL, 9999);
    assert_eq!(its(&mut engine).keep[0].count, MOST_KEPT);
    engine.keep_fabricated(at(), COIL, 0);
    engine.set_fabrication_runs(at(), 0, 0);
    assert!(engine.base_level_mut().fabricators.is_empty());
}

#[test]
fn saves_keep_the_queue_and_the_run() {
    let mut engine = room(2);
    worker(&mut engine, (6, 6), 5);
    put(&mut engine, (4, 6), COPPER, 9);
    put(&mut engine, (3, 6), STEEL, 9);
    engine.queue_fabrication(at(), COIL, 3);
    engine.keep_fabricated(at(), MACHINE_PARTS, 2);
    let before = engine.canonical_hash();
    until(&mut engine, 200, |e| {
        let level = level_of(e.grids(), at()).unwrap();
        level.fabricators.get(&AT).is_some_and(|f| f.done > 1000)
    });
    assert_ne!(engine.canonical_hash(), before);
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    assert_eq!(its(&mut loaded), its(&mut engine));
    for _ in 0..400 {
        assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
        loaded.tick();
        engine.tick();
    }
    assert!(count(&loaded, CABLE) >= 10);
    // What a fabricator can't be at is refused.
    let mut state = engine.sim_state();
    let wrong = Fabricating {
        loaded: vec![1],
        ..Fabricating::default()
    };
    state.grids[0].levels[0].fabricators.insert(AT, wrong);
    assert!(GameEngine::from_sim_state(&state).is_err());
}

/// Recipes made at a stove, and what they take and make.
const BREAD: u16 = 100;
const SOUP: u16 = 110;
const WHEAT: u16 = 119;
const LOAF: u16 = 126;

#[test]
fn a_stove_cooks_and_neither_makes_what_the_other_does() {
    let mut engine = room(2);
    engine.queue_fabrication(at(), BREAD, 1);
    assert_eq!(its(&mut engine), Fabricating::default(), "no oven");
    let map = &mut engine.base_level_mut().tile_map;
    map.set_tile(AT.0, AT.1, TileKind::Stove).unwrap();
    engine.queue_fabrication(at(), COIL, 1);
    assert_eq!(its(&mut engine), Fabricating::default(), "no press");
    // Anyone can bake bread, crew nobody taught too.
    let who = worker(&mut engine, (2, 9), 0);
    put(&mut engine, (9, 9), WHEAT, 5);
    engine.keep_fabricated(at(), BREAD, 2);
    until(&mut engine, 900, |e| in_front(e, LOAF) == 2);
    assert_eq!(count(&engine, WHEAT), 3);
    let earned = engine.ecs.get::<skills::Practice>(who);
    assert!(earned.is_some(), "cooking teaches");
    let view = engine.fabricator_view(at()).unwrap();
    assert_eq!((view.kind, view.name.as_str()), (TileKind::Stove, "Stove"));
    assert!(view.recipes.iter().any(|r| r.id == SOUP));
    assert!(view.recipes.iter().all(|r| r.id != COIL));
}
