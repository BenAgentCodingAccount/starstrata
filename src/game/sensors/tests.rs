//! Tests of hull sensors: what each finds, power, pings, the console and
//! saves.

use super::*;
use crate::game::atmosphere::Atmosphere;
use crate::game::jobs::{JobAssignment, JobKind};
use crate::game::pawn_orders::PawnOrder;
use crate::game::sector::sites::{SiteSignature, SCANNED};
use crate::game::skills::{Practice, Skills};
use crate::game::test_support::*;
use crate::game::world::{Decoration, Heading, SubfloorKind, TileMap, WorkingOn};
use crate::game::GameEngine;
use bevy_ecs::entity::Entity;

/// Where the first sensor hangs, outside the north wall of the room.
const HUNG: (u16, u16) = (3, 3);
const CONSOLE: (u16, u16) = (8, 7);
/// The site the tests look at.
const SITE: SectorId = SectorId(2);

/// A room in space (floor x 2..=11, y 5..=9) with a cable under its north
/// row, `sensors` hanging outside from [`HUNG`] on, a console, and
/// `reactors` of 20 each; nobody in it, and one site to find, `distance`
/// away.
fn room(
    sensors: &[TileKind],
    reactors: u16,
    signature: SiteSignature,
    distance: i32,
) -> GameEngine {
    let mut map = TileMap::filled(14, 12, TileKind::Space);
    for y in 4..=10 {
        for x in 1..=12 {
            let wall = y == 4 || y == 10 || x == 1 || x == 12;
            let kind = if wall {
                TileKind::Wall
            } else {
                TileKind::Floor
            };
            map.set_tile(x, y, kind).unwrap();
        }
    }
    for x in 2..=11 {
        map.lay(x, 5, SubfloorKind::Cable).unwrap();
    }
    map.lay(CONSOLE.0, 6, SubfloorKind::Cable).unwrap();
    map.set_tile(CONSOLE.0, CONSOLE.1, TileKind::SensorConsole)
        .unwrap();
    for (x, &kind) in (HUNG.0..).zip(sensors) {
        map.set_tile(x, HUNG.1, kind).unwrap();
        map.set_heading(x, HUNG.1, Heading::N).unwrap();
    }
    let mut engine = GameEngine::new(map);
    let level = engine.base_level_mut();
    level.atmos = Atmosphere::new_filled(&level.tile_map);
    for i in 0..reactors {
        engine.spawn_with_id((Position::primary(2 + 2 * i, 6), Decoration { kind: 1 }));
    }
    let mut sites = engine.sector_map_mut();
    sites.sites.truncate(3);
    let site = sites.get_mut(SITE).unwrap();
    site.signature = signature;
    site.coords = (distance, 0);
    site.kind = SiteKind::Derelict;
    site.intel = IntelLevel::Unknown;
    site.scan_progress = 0;
    engine
}

const HOT: SiteSignature = SiteSignature {
    thermal: 700,
    em: 50,
    radar_rcs: 100,
};
const LOUD: SiteSignature = SiteSignature {
    thermal: 50,
    em: 700,
    radar_rcs: 100,
};
const DARK: SiteSignature = SiteSignature {
    thermal: 30,
    em: 20,
    radar_rcs: 800,
};

fn site(engine: &GameEngine) -> &SectorSite {
    engine.sector_map().get(SITE).unwrap()
}

fn progress(engine: &GameEngine) -> u32 {
    site(engine).scan_progress * 1000 + site(engine).scan_part
}

fn radar() -> Position {
    Position::primary(HUNG.0, HUNG.1)
}

/// Add `count` full battery banks by the cable.
fn banks(engine: &mut GameEngine, count: u16) {
    let full = engine.defs().battery().capacity;
    let level = engine.base_level_mut();
    for i in 0..count {
        let at = (11 - i, 6);
        level
            .tile_map
            .set_tile(at.0, at.1, TileKind::Battery)
            .unwrap();
        level.batteries.insert(at, full);
    }
}

/// Ticks until the site is resolved, pinging whenever it can.
fn ticks_to_resolve(engine: &mut GameEngine) -> u32 {
    let mut seen = vec![IntelLevel::Unknown];
    for tick in 0..20_000 {
        let _ = engine.ping(radar());
        engine.tick();
        let intel = site(engine).intel;
        if seen.last() != Some(&intel) {
            seen.push(intel);
        }
        if intel == IntelLevel::Resolved {
            assert_eq!(site(engine).scan_progress, SCANNED);
            assert!(seen.is_sorted());
            return tick;
        }
    }
    panic!("not resolved: {:?}", site(engine));
}

/// Nobody mans anything: the crew of a bare engine are none.
fn alone(kind: TileKind, signature: SiteSignature) -> u32 {
    let mut engine = room(&[kind], 2, signature, 30);
    if kind == TileKind::ActiveRadar {
        banks(&mut engine, 4);
    }
    engine.tick();
    ticks_to_resolve(&mut engine)
}

#[test]
fn any_one_sensor_resolves_any_site_and_each_is_best_at_its_own() {
    use TileKind::{ActiveRadar, PassiveRadar, Telescope};
    let of = |signature| [Telescope, PassiveRadar, ActiveRadar].map(|k| alone(k, signature));
    let (hot, loud, dark) = (of(HOT), of(LOUD), of(DARK));
    assert!(hot[0] < hot[1] && hot[0] < hot[2], "{hot:?}");
    assert!(loud[1] < loud[0] && loud[1] < loud[2], "{loud:?}");
    assert!(dark[2] * 3 < dark[0] && dark[2] * 3 < dark[1], "{dark:?}");
    // About three minutes at ten ticks a second.
    assert!((1500..2100).contains(&hot[0]), "{hot:?}");
    assert!((1500..2100).contains(&loud[1]), "{loud:?}");
}

#[test]
fn the_steps_of_what_is_known_are_told() {
    let mut engine = room(&[TileKind::Telescope], 1, HOT, 30);
    ticks_to_resolve(&mut engine);
    let log = &engine
        .ecs
        .resource::<crate::game::activity::ActivityLog>()
        .entries;
    let told: Vec<&str> = log.iter().map(|e| e.text.as_str()).collect();
    let name = &site(&engine).name;
    let identified = format!("Sensors identified {name}: a derelict");
    let steps = [
        "Sensors picked up an unknown contact",
        "Sensors: a contact looks like a derelict",
        &identified,
    ];
    let sensors: Vec<&str> = told
        .into_iter()
        .filter(|t| t.starts_with("Sensors"))
        .collect();
    assert_eq!(sensors, steps);
}

#[test]
fn without_power_or_out_of_reach_nothing_is_found() {
    let all = [
        TileKind::Telescope,
        TileKind::PassiveRadar,
        TileKind::ActiveRadar,
    ];
    let mut dead = room(&all, 0, HOT, 30);
    let mut far = room(&all[..2], 2, HOT, 1000);
    for _ in 0..200 {
        dead.tick();
        far.tick();
    }
    assert_eq!((progress(&dead), progress(&far)), (0, 0));
    let radar = Position::primary(HUNG.0 + 2, HUNG.1);
    assert_eq!(dead.ping(radar), Err(NO_POWER));
    dead.tick();
    assert_eq!(progress(&dead), 0);
}

#[test]
fn two_sensors_find_twice_as_much() {
    let run = |sensors: &[TileKind]| {
        let mut engine = room(sensors, 2, HOT, 30);
        for _ in 0..50 {
            engine.tick();
        }
        progress(&engine)
    };
    let one = run(&[TileKind::Telescope]);
    assert!(one > 0);
    assert_eq!(run(&[TileKind::Telescope; 2]), 2 * one);
}

#[test]
fn a_ping_takes_a_burst_from_the_batteries_and_then_cools_down() {
    let mut engine = room(&[TileKind::ActiveRadar], 1, DARK, 30);
    engine.tick();
    let weak = engine.ping(radar());
    assert!(weak.is_err(), "one reactor alone can't");
    banks(&mut engine, 4);
    engine.tick();
    let stored = |e: &GameEngine| e.base_level().batteries.values().sum::<u32>();
    let before = stored(&engine);
    assert_eq!(engine.ping(radar()), Ok(()));
    assert_eq!(progress(&engine), 0, "it is for the tick to do");
    engine.tick();
    assert!(stored(&engine) < before);
    let got = progress(&engine);
    assert!(got >= 300_000, "{got}");
    assert!(engine.ping(radar()).is_err(), "cooling down");
    let wait = engine.radars()[0].wait;
    assert_eq!(wait, engine.defs().sensors.ping().unwrap().cooldown_ticks);
    for _ in 0..wait {
        assert!(engine.ping(radar()).is_err());
        engine.tick();
    }
    assert_eq!(progress(&engine), got, "no ping, nothing more");
    assert_eq!(engine.ping(radar()), Ok(()));
}

#[test]
fn a_ping_is_heard_by_a_hostile_outpost_and_brings_nobody() {
    let mut engine = room(&[TileKind::ActiveRadar], 2, DARK, 30);
    banks(&mut engine, 4);
    let people =
        |e: &GameEngine| crate::game::read::with::<crate::game::medical::Body>(&e.ecs).count();
    engine.sector_map_mut().get_mut(SITE).unwrap().kind = SiteKind::HostileOutpost;
    engine.tick();
    let before = people(&engine);
    engine.ping(radar()).unwrap();
    for _ in 0..50 {
        engine.tick();
    }
    let exposed = site(&engine).hostile_exposure;
    let emission = engine.defs().sensors.of(TileKind::ActiveRadar).unwrap();
    assert_eq!(exposed, emission.emission);
    assert_eq!(people(&engine), before);
    // Nor does anyone who is not hostile, or a sensor that only listens.
    assert!(engine.sector_map().sites[..2]
        .iter()
        .all(|s| s.hostile_exposure == 0));
    let mut quiet = room(&[TileKind::Telescope], 2, HOT, 30);
    quiet.sector_map_mut().get_mut(SITE).unwrap().kind = SiteKind::HostileOutpost;
    for _ in 0..50 {
        quiet.tick();
    }
    assert_eq!(site(&quiet).hostile_exposure, 0);
}

fn crew(engine: &mut GameEngine, level: u8) -> Entity {
    spawn_crew_at(engine, 4, 9);
    let who = crew_entity_at(engine, 4, 9).unwrap();
    let skills = Skills([level; crate::game::defs::SKILL_COUNT]);
    engine.ecs.entity_mut(who).insert(skills);
    who
}

#[test]
fn crew_man_the_console_learn_and_make_the_sensors_better() {
    let mut engine = room(&[TileKind::Telescope], 2, HOT, 30);
    let who = crew(&mut engine, 4);
    let console = Position::primary(CONSOLE.0, CONSOLE.1);
    for _ in 0..100 {
        engine.tick();
    }
    let job = engine.ecs.get::<JobAssignment>(who).map(|j| j.job);
    assert_eq!(job, Some(JobKind::ManSensors { console }));
    assert_eq!(engine.ecs.get::<WorkingOn>(who), Some(&WorkingOn(console)));
    let before = progress(&engine);
    engine.tick();
    let manned = progress(&engine) - before;
    let mut nobody = room(&[TileKind::Telescope], 2, HOT, 30);
    nobody.tick();
    nobody.tick();
    let before = progress(&nobody);
    nobody.tick();
    let alone = progress(&nobody) - before;
    assert_eq!(manned, alone * 120 / 100);
    assert!(engine.ecs.get::<Practice>(who).is_some());
    // With all found there is nothing to sit there for.
    engine.sector_map_mut().get_mut(SITE).unwrap().resolve();
    for _ in 0..10 {
        engine.tick();
    }
    assert!(engine.ecs.get::<WorkingOn>(who).is_none());
    assert!(engine.ecs.get::<JobAssignment>(who).is_none());
}

#[test]
fn the_most_skilled_goes_to_the_console_not_the_nearest() {
    let mut engine = room(&[TileKind::Telescope], 2, HOT, 30);
    let skilled = crew(&mut engine, 4);
    // Right in front of it.
    spawn_crew_at(&mut engine, CONSOLE.0, CONSOLE.1 + 1);
    let near = crew_entity_at(&mut engine, CONSOLE.0, CONSOLE.1 + 1).unwrap();
    let skills = Skills([1; crate::game::defs::SKILL_COUNT]);
    engine.ecs.entity_mut(near).insert(skills);
    for _ in 0..20 {
        engine.tick();
    }
    assert!(engine.ecs.get::<JobAssignment>(near).is_none());
    let job = engine.ecs.get::<JobAssignment>(skilled).map(|j| j.job);
    let console = Position::primary(CONSOLE.0, CONSOLE.1);
    assert_eq!(job, Some(JobKind::ManSensors { console }));
}

#[test]
fn a_shift_ends_and_other_work_comes_first() {
    let mut engine = room(&[TileKind::Telescope], 2, HOT, 30);
    let who = crew(&mut engine, 4);
    let shift = engine.defs().sensors.shift_ticks;
    let mut sat = 0;
    let mut got_up = false;
    for _ in 0..shift + 50 {
        engine.tick();
        let at_it = engine.ecs.get::<WorkingOn>(who).is_some();
        got_up |= sat > 0 && !at_it;
        sat += u64::from(at_it);
    }
    assert!(got_up && sat > shift / 2, "{sat}");
}

#[test]
fn orders_send_them_to_a_console_and_away_from_it() {
    let mut engine = room(&[TileKind::Telescope], 2, HOT, 30);
    let who = crew(&mut engine, 4);
    let console = Position::primary(CONSOLE.0, CONSOLE.1);
    let shift = engine.defs().sensors.shift_ticks;
    let sits = |e: &GameEngine| e.ecs.get::<WorkingOn>(who) == Some(&WorkingOn(console));
    engine.tick();
    // Sent there, they stay past the end of a shift.
    assert!(engine.order_now(who, PawnOrder::ManSensors(console)));
    for _ in 0..shift + 60 {
        engine.tick();
    }
    assert!(sits(&engine) && engine.ecs.get::<JobAssignment>(who).is_none());
    // With another order after it, they go at the end of the next one.
    let there = Position::primary(3, 9);
    assert!(engine.order(who, PawnOrder::Move(there)));
    let went = (0..shift + 60).any(|_| {
        engine.tick();
        engine.ecs.get::<Position>(who) == Some(&there)
    });
    assert!(went);
    // One there by themselves goes at once.
    for _ in 0..600 {
        if sits(&engine) {
            break;
        }
        engine.tick();
    }
    assert!(sits(&engine) && engine.ecs.get::<JobAssignment>(who).is_some());
    assert!(engine.order(who, PawnOrder::Move(there)));
    engine.tick();
    engine.tick();
    assert!(!sits(&engine));
}

#[test]
fn what_is_found_and_a_radar_cooling_down_are_saved() {
    let mut engine = room(&[TileKind::ActiveRadar, TileKind::Telescope], 2, HOT, 30);
    banks(&mut engine, 4);
    crew(&mut engine, 4);
    engine.sector_map_mut().get_mut(SITE).unwrap().kind = SiteKind::HostileOutpost;
    for _ in 0..60 {
        engine.tick();
    }
    engine.ping(radar()).unwrap();
    // Told to ping but not done yet, and then cooling down.
    for ticks in [0, 5] {
        for _ in 0..ticks {
            engine.tick();
        }
        let state = engine.sim_state();
        let mut loaded = GameEngine::from_sim_state(&state).unwrap();
        assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
        for _ in 0..30 {
            loaded.tick();
            engine.tick();
        }
        assert_eq!(loaded.sector_map(), engine.sector_map());
        assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
        assert!(!loaded.base_level().radars.is_empty());
    }
    assert!(site(&engine).hostile_exposure > 0 && site(&engine).scan_part > 0);
    let mut state = engine.sim_state();
    let radars = &mut state.grids[0].levels[0].radars;
    radars.values_mut().for_each(|r| r.wait = 1_000_000);
    assert!(GameEngine::from_sim_state(&state).is_err());
}

/// With power they see raiders coming, the better sensor farther out.
#[test]
fn the_best_powered_sensor_says_how_early_raiders_are_seen() {
    let warned = |sensors: &[TileKind], reactors| {
        let mut engine = room(sensors, reactors, HOT, 10);
        engine.tick();
        let sector = engine.grids().primary().sector;
        warning(&engine.ecs, engine.grids(), sector)
    };
    use TileKind::{PassiveRadar, Telescope};
    assert_eq!(warned(&[], 1), 0);
    assert_eq!(warned(&[PassiveRadar], 0), 0, "no power");
    assert_eq!(warned(&[Telescope], 1), 600);
    assert_eq!(warned(&[Telescope, PassiveRadar], 2), 900);
}
