//! Tests of refineries: the ore, the power, the fumes, and crew working
//! one by themselves.

use super::*;
use crate::game::atmosphere::Atmosphere;
use crate::game::equipment::Equipment;
use crate::game::heading::Heading;
use crate::game::jobs::board::SUPPLY_LOOK_TICKS;
use crate::game::jobs::{JobAssignment, JobKind};
use crate::game::pawn_orders::PawnOrder;
use crate::game::read;
use crate::game::skills::Skills;
use crate::game::test_support::*;
use crate::game::world::PersistId;
use crate::game::world::{SubfloorKind, TileMap};
use crate::game::GameEngine;

const ALLOY_ORE: u16 = 97;
const ALLOY: u16 = 100;
const TITANIUM_ORE: u16 = 96;
/// The refinery, facing south.
const AT: (u16, u16) = (6, 4);
const FRONT: (u16, u16) = (6, 5);

/// A 12 x 12 room full of air with a refinery at [`AT`] under a cable, fed
/// by `reactors`, and nobody in it.
fn room(reactors: u16) -> GameEngine {
    let mut map = TileMap::filled(12, 12, TileKind::Floor);
    for i in 0..12 {
        for (x, y) in [(i, 0), (i, 11), (0, i), (11, i)] {
            map.set_tile(x, y, TileKind::Wall).unwrap();
        }
    }
    for x in 1..=10 {
        map.lay(x, 3, SubfloorKind::Cable).unwrap();
    }
    map.set_tile(AT.0, AT.1, TileKind::Refinery).unwrap();
    let mut engine = GameEngine::new(map);
    weaken_reactors(&mut engine);
    let level = engine.base_level_mut();
    level.atmos = Atmosphere::new_filled(&level.tile_map);
    for i in 0..reactors {
        let at = Position::primary(1 + 2 * i, 2);
        engine.spawn_with_id((at, crate::game::world::Decoration { kind: 1 }));
    }
    engine.tick();
    engine
}

fn at() -> Position {
    Position::primary(AT.0, AT.1)
}

/// Someone at `(x, y)` who can carry and refine.
fn worker(engine: &mut GameEngine, (x, y): (u16, u16)) -> Entity {
    spawn_crew_at(engine, x, y);
    let who = crew_entity_at(engine, x, y).unwrap();
    let skilled = Skills([5; crate::game::defs::SKILL_COUNT]);
    engine
        .ecs
        .entity_mut(who)
        .insert((Equipment::default(), skilled));
    who
}

fn ore(engine: &mut GameEngine, (x, y): (u16, u16), kind: u16, count: u16) -> Entity {
    let item = engine.defs().new_item(kind, count);
    engine.spawn_with_id((Position::primary(x, y), item))
}

/// How many of `kind` there are, on the floor or carried.
fn count(engine: &GameEngine, kind: u16) -> u16 {
    read::with::<Item>(&engine.ecs)
        .filter(|(_, i)| i.item_type_id == kind)
        .map(|(_, i)| i.stack_count)
        .sum()
}

fn load_of(engine: &GameEngine) -> Option<Refining> {
    engine.base_level().refining.get(&AT).copied()
}

/// All the carbon dioxide in the room.
fn co2(engine: &GameEngine) -> u64 {
    let gas = &engine.base_level().atmos.amounts[Gas::CO2 as usize];
    gas.iter().map(|&n| u64::from(n)).sum()
}

fn put_in(engine: &mut GameEngine, ore: u16, count: u16) {
    let load = Refining {
        ore,
        variant: None,
        count,
        done: 0,
    };
    engine.base_level_mut().refining.insert(AT, load);
}

fn job(engine: &GameEngine, who: Entity) -> Option<JobKind> {
    engine.ecs.get::<JobAssignment>(who).map(|a| a.job)
}

fn until(engine: &mut GameEngine, ticks: u32, done: impl Fn(&GameEngine) -> bool) -> bool {
    for _ in 0..ticks {
        if done(engine) {
            return true;
        }
        engine.tick();
    }
    done(engine)
}

#[test]
fn crew_fetch_ore_refine_it_and_leave_what_it_makes_in_front() {
    let mut engine = room(4);
    let who = worker(&mut engine, (2, 8));
    ore(&mut engine, (9, 9), ALLOY_ORE, 4);
    for _ in 0..SUPPLY_LOOK_TICKS {
        engine.tick();
    }
    assert!(
        matches!(
            job(&engine, who),
            Some(JobKind::RefineOre { load: Some(_), .. })
        ),
        "{:?}",
        job(&engine, who)
    );
    assert!(until(&mut engine, 200, |e| load_of(e).is_some()));
    assert_eq!(count(&engine, ALLOY_ORE), 0, "it went in");
    assert!(until(&mut engine, 600, |e| count(e, ALLOY) == 4));
    let front = Position::primary(FRONT.0, FRONT.1);
    let lies = read::with::<Item>(&engine.ecs)
        .any(|(e, i)| i.item_type_id == ALLOY && e.get::<Position>() == Some(&front));
    assert!(lies, "on the floor in front");
    assert_eq!(load_of(&engine), None);
    assert!(until(&mut engine, 5, |e| job(e, who).is_none()));
}

#[test]
fn what_it_makes_is_as_good_as_the_ore() {
    use crate::game::crafting::grade::graded;
    let mut engine = room(4);
    worker(&mut engine, (2, 8));
    let stack = ore(&mut engine, (3, 8), ALLOY_ORE, 4);
    let fine = graded(&mut engine.ecs, ALLOY_ORE, 8);
    engine.ecs.get_mut::<Item>(stack).unwrap().variant = fine;
    assert!(until(&mut engine, 200, |e| load_of(e).is_some()));
    assert_eq!(load_of(&engine).unwrap().variant, fine);
    assert!(GameEngine::from_sim_state(&engine.sim_state()).is_ok());
    assert!(until(&mut engine, 600, |e| count(e, ALLOY) == 4));
    let made = graded(&mut engine.ecs, ALLOY, 8);
    let kept = read::with::<Item>(&engine.ecs)
        .filter(|(_, i)| i.item_type_id == ALLOY)
        .all(|(_, i)| made.is_some() && i.variant == made);
    assert!(kept);
}

#[test]
fn the_ore_most_wanted_goes_first_and_no_more_than_a_load() {
    let mut engine = room(4);
    let who = worker(&mut engine, (2, 8));
    ore(&mut engine, (3, 8), TITANIUM_ORE, 20);
    ore(&mut engine, (9, 9), ALLOY_ORE, 15);
    assert!(until(&mut engine, 200, |e| load_of(e).is_some()));
    let load = load_of(&engine).unwrap();
    assert_eq!((load.ore, load.count), (ALLOY_ORE, 10));
    assert_eq!(count(&engine, ALLOY_ORE), 5, "the rest stays");
    assert!(job(&engine, who).is_some());
}

#[test]
fn without_power_nobody_refines_and_nothing_is_let_out() {
    // One reactor is a third of what it draws.
    let mut engine = room(1);
    assert!(!runs(engine.base_level(), AT));
    let who = worker(&mut engine, (6, 5));
    ore(&mut engine, (5, 6), ALLOY_ORE, 4);
    put_in(&mut engine, ALLOY_ORE, 4);
    let mut quiet = room(1);
    worker(&mut quiet, (6, 5));
    for _ in 0..40 {
        engine.tick();
        quiet.tick();
    }
    assert_eq!(job(&engine, who), None);
    assert_eq!(load_of(&engine).unwrap().done, 0);
    assert_eq!(co2(&engine), co2(&quiet), "only their breath");
}

#[test]
fn switched_off_it_draws_nothing_and_gets_no_job() {
    let mut engine = room(4);
    assert_eq!(engine.switch_at(at()), Some(true), "it starts on");
    engine.switch_machine(at(), false);
    let who = worker(&mut engine, (6, 5));
    ore(&mut engine, (5, 6), ALLOY_ORE, 4);
    for _ in 0..5 {
        engine.tick();
    }
    assert_eq!(engine.switch_at(at()), Some(false));
    assert!(!runs(engine.base_level(), AT));
    let demand: u32 = engine
        .power_status()
        .networks
        .iter()
        .map(|n| n.demand)
        .sum();
    assert_eq!(demand, 0);
    assert_eq!(job(&engine, who), None);
    engine.switch_machine(at(), true);
    for _ in 0..=SUPPLY_LOOK_TICKS {
        engine.tick();
    }
    assert!(job(&engine, who).is_some(), "on again");
}

#[test]
fn at_work_it_fouls_the_air_and_scrubbers_clear_it() {
    let run = |scrubbers: &[(u16, u16)]| {
        let mut engine = room(5);
        for &(x, y) in scrubbers {
            let map = &mut engine.base_level_mut().tile_map;
            map.set_tile(x, y, TileKind::Scrubber).unwrap();
        }
        worker(&mut engine, FRONT);
        put_in(&mut engine, ALLOY_ORE, 10);
        engine.tick();
        engine.tick();
        let mut each = Vec::new();
        for _ in 0..100 {
            engine.tick();
            each.push(co2(&engine));
        }
        assert!(load_of(&engine).unwrap().done > 0);
        each
    };
    let foul = run(&[]);
    assert!(foul.windows(2).all(|w| w[1] > w[0] + 1000), "every tick");
    let clear = run(&[(4, 4), (5, 2), (7, 2), (8, 4)]);
    assert!(
        clear[99] < foul[99] / 5,
        "{} with, {} without",
        clear[99],
        foul[99]
    );
}

#[test]
fn nobody_goes_to_work_in_its_fumes() {
    let mut engine = room(4);
    let who = worker(&mut engine, (2, 8));
    let body = crate::game::medical::Body::default();
    engine.ecs.entity_mut(who).insert(body);
    put_in(&mut engine, ALLOY_ORE, 2);
    let level = engine.base_level_mut();
    level.atmos.add_gas(FRONT.0, FRONT.1, Gas::CO2, 2_000_000);
    engine.tick();
    assert_eq!(job(&engine, who), None);
}

#[test]
fn left_alone_it_waits_and_someone_works_it_off() {
    let mut engine = room(4);
    put_in(&mut engine, ALLOY_ORE, 2);
    let before = co2(&engine);
    for _ in 0..20 {
        engine.tick();
    }
    assert_eq!(load_of(&engine).unwrap().done, 0);
    assert_eq!(co2(&engine), before);
    let who = worker(&mut engine, (2, 8));
    engine.tick();
    let refinery = at();
    let load = None;
    let resume = JobKind::RefineOre { refinery, load };
    assert_eq!(job(&engine, who), Some(resume));
    assert!(until(&mut engine, 600, |e| count(e, ALLOY) == 2));
}

#[test]
fn an_order_comes_before_it_and_someone_can_be_ordered_to_it() {
    let mut engine = room(4);
    let who = worker(&mut engine, (6, 6));
    put_in(&mut engine, ALLOY_ORE, 5);
    assert!(until(&mut engine, 50, |e| load_of(e).unwrap().done > 0));
    let away = Position::primary(2, 9);
    assert!(engine.order_now(who, PawnOrder::Move(away)));
    assert!(until(&mut engine, 200, |e| e.ecs.get::<Position>(who)
        == Some(&away)));
    let done = load_of(&engine).unwrap().done;
    engine.tick();
    assert_eq!(load_of(&engine).unwrap().done, done, "nobody works at it");
    let item = None;
    assert!(engine.order(who, PawnOrder::Refine { item, at: at() }));
    assert!(until(&mut engine, 60, |e| load_of(e).unwrap().done > done));
}

#[test]
fn taken_away_it_leaves_its_ore() {
    let mut engine = room(4);
    put_in(&mut engine, ALLOY_ORE, 7);
    let map = &mut engine.base_level_mut().tile_map;
    map.set_tile(AT.0, AT.1, TileKind::Floor).unwrap();
    engine.tick();
    assert_eq!(count(&engine, ALLOY_ORE), 7);
    assert_eq!(load_of(&engine), None);
}

#[test]
fn halfway_through_it_saves_and_goes_on_the_same() {
    let mut engine = room(4);
    worker(&mut engine, (2, 8));
    ore(&mut engine, (9, 9), ALLOY_ORE, 4);
    let halfway = |e: &GameEngine| load_of(e).is_some_and(|l| l.done > 5000);
    assert!(until(&mut engine, 600, halfway));
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    assert_eq!(load_of(&loaded), load_of(&engine));
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    for _ in 0..300 {
        engine.tick();
        loaded.tick();
    }
    assert_eq!(count(&loaded, ALLOY), 4);
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    // A load no refinery holds is no save of the game's.
    put_in(&mut engine, ALLOY, 1);
    assert!(GameEngine::from_sim_state(&engine.sim_state()).is_err());
}

#[test]
fn the_possessed_load_it_with_e_and_switch_it_empty_handed() {
    let mut engine = room(4);
    let who = worker(&mut engine, FRONT);
    engine.set_player(who);
    engine.ecs.entity_mut(who).insert(Heading::N);
    let stack = ore(&mut engine, FRONT, ALLOY_ORE, 3);
    let press = |engine: &mut GameEngine| {
        engine.enqueue(PlayerCommand::Interact);
        engine.tick();
        engine.tick();
    };
    press(&mut engine);
    assert_eq!(engine.switch_at(at()), Some(false), "nothing in hand");
    press(&mut engine);
    assert_eq!(engine.switch_at(at()), Some(true));
    engine.tick();
    let id = engine.ecs.get::<PersistId>(stack).unwrap().0;
    crate::game::equipment::rules::pick_up(&mut engine.ecs, who, stack, u16::MAX).unwrap();
    assert!(carried::find_by_id(&engine.ecs, who, id).is_some());
    press(&mut engine);
    assert_eq!(load_of(&engine).map(|l| l.count), Some(3));
    assert!(until(&mut engine, 300, |e| count(e, ALLOY) == 3));
    assert_eq!(engine.switch_at(at()), Some(true));
}

/// The demo station's refinery keeps the room's air fit to breathe.
#[test]
fn the_demo_refinery_room_stays_breathable() {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    let mut refineries = Vec::new();
    for grid in engine.grids().iter() {
        for (z, level) in grid.levels.iter() {
            let (kinds, w) = (level.tile_map.cells().0, level.tile_map.width());
            for (i, _) in kinds
                .iter()
                .enumerate()
                .filter(|(_, &k)| k == TileKind::Refinery)
            {
                let (x, y) = ((i % usize::from(w)) as u16, (i / usize::from(w)) as u16);
                refineries.push(Position::new(grid.id, x, y, z));
            }
        }
    }
    let [refinery, _] = refineries[..] else {
        panic!("two refineries: {refineries:?}");
    };
    assert!(
        runs(level_of(engine.grids(), refinery).unwrap(), refinery.xy()),
        "the station powers it"
    );
    let who = worker(&mut engine, (refinery.x, refinery.y + 1));
    let item = engine.defs().new_item(ALLOY_ORE, 20);
    engine.spawn_with_id((Position::primary(refinery.x + 4, refinery.y + 4), item));
    let mut worst = 0;
    for _ in 0..1500 {
        engine.tick();
        let air = level_of(engine.grids(), refinery)
            .unwrap()
            .atmos
            .mix(refinery.x, refinery.y + 1);
        worst = worst.max(air.partial_pa(Gas::CO2));
        let bad = crate::game::look::BadAir::of(engine.defs(), &air);
        assert_eq!(bad, None, "{worst} Pa of carbon dioxide");
    }
    assert!(count(&engine, ALLOY) >= 10, "{:?}", job(&engine, who));
    println!("worst {worst} Pa");
}

#[test]
fn crew_refine_what_the_reactors_burn_before_any_other_ore() {
    const URANIUM_ORE: u16 = 168;
    const URANIUM: u16 = 169;
    let mut engine = room(3);
    worker(&mut engine, (2, 9));
    ore(&mut engine, (4, 9), ALLOY_ORE, 2);
    ore(&mut engine, (8, 9), URANIUM_ORE, 3);
    let made = until(&mut engine, 1500, |e| count(e, URANIUM) == 3);
    assert!(made, "a sheet of each");
    assert_eq!((count(&engine, URANIUM_ORE), count(&engine, ALLOY)), (0, 0));
}
