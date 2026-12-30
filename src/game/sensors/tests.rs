//! Tests of hull sensors: what each finds, power, pings, the console and
//! saves.

use super::*;
use crate::game::atmosphere::Atmosphere;
use crate::game::jobs::{JobAssignment, JobKind};
use crate::game::pawn_orders::PawnOrder;
use crate::game::sector::sites::{SiteSignature, BLIP_AT, ROUGH_AT};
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
    weaken_reactors(&mut engine);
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
    thermal: 0,
    em: 0,
    radar_rcs: 800,
};

fn site(engine: &GameEngine) -> &SectorSite {
    engine.sector_map().get(SITE).unwrap()
}

fn progress(engine: &GameEngine) -> u32 {
    site(engine).scan_progress * 1000 + site(engine).scan_part
}

/// The narrowest ping at the site, which lies to the right.
const AT_IT: PingAim = PingAim {
    angle: 16384,
    width: 8,
};

/// Someone who is at the console for good, `level` good at it.
fn keeps_watch(engine: &mut GameEngine, level: u8) -> Entity {
    let who = crew(engine, level);
    let console = Position::primary(CONSOLE.0, CONSOLE.1);
    engine.tick();
    assert!(engine.order_now(who, PawnOrder::ManSensors(console)));
    for _ in 0..100 {
        engine.tick();
    }
    assert_eq!(engine.ecs.get::<WorkingOn>(who), Some(&WorkingOn(console)));
    who
}

/// Put the site `points` of scan progress on.
fn set_progress(engine: &mut GameEngine, points: u32) {
    let mut map = engine.sector_map_mut();
    let site = map.get_mut(SITE).unwrap();
    (site.scan_progress, site.scan_part) = (points, 0);
    site.intel = match points {
        ROUGH_AT.. => IntelLevel::RoughType,
        BLIP_AT.. => IntelLevel::Blip,
        _ => IntelLevel::Unknown,
    };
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

#[test]
fn listening_alone_finds_but_never_tells_what() {
    let mut engine = room(&[TileKind::Telescope], 2, HOT, 30);
    set_progress(&mut engine, BLIP_AT - 1);
    let listen = |e: &mut GameEngine, ticks| (0..ticks).for_each(|_| e.tick());
    listen(&mut engine, 200);
    assert_eq!(site(&engine).intel, IntelLevel::Blip);
    set_progress(&mut engine, ROUGH_AT - 1);
    listen(&mut engine, 400);
    assert_eq!(site(&engine).intel, IntelLevel::Blip, "nobody listens");
    assert_eq!(site(&engine).scan_progress, ROUGH_AT - 1);
    // With someone at the console its kind, and never more.
    keeps_watch(&mut engine, 4);
    listen(&mut engine, 100);
    assert_eq!(site(&engine).intel, IntelLevel::RoughType);
    set_progress(&mut engine, 999);
    listen(&mut engine, 200);
    assert_eq!(site(&engine).intel, IntelLevel::RoughType);
}

#[test]
fn each_listens_best_for_its_own_and_none_hears_the_silent() {
    let of = |kind, signature| {
        let mut engine = room(&[kind], 2, signature, 30);
        for _ in 0..200 {
            engine.tick();
        }
        progress(&engine)
    };
    use TileKind::{ActiveRadar, PassiveRadar, Telescope};
    assert!(of(Telescope, HOT) > of(PassiveRadar, HOT));
    assert!(of(PassiveRadar, LOUD) > of(Telescope, LOUD));
    for kind in [Telescope, PassiveRadar, ActiveRadar] {
        assert_eq!(of(kind, DARK), 0, "{kind:?}");
    }
    assert_eq!(of(ActiveRadar, HOT), 0, "it only pings");
}

#[test]
fn the_steps_of_what_is_known_are_told() {
    let mut engine = room(&[TileKind::ActiveRadar], 2, DARK, 30);
    banks(&mut engine, 4);
    engine.tick();
    for (points, aim) in [(0, 120), (0, 30), (0, 8)] {
        set_progress(&mut engine, points);
        engine.base_level_mut().radars.clear();
        banks(&mut engine, 4);
        engine.tick();
        let aim = PingAim {
            width: aim,
            ..AT_IT
        };
        engine.ping(radar(), aim).unwrap();
        engine.tick();
    }
    let log = &engine
        .ecs
        .resource::<crate::game::activity::ActivityLog>()
        .entries;
    let told: Vec<&str> = log.iter().map(|e| e.text.as_str()).collect();
    let found = site(&engine);
    let size = crate::game::sector::size_in_words(found.kind, found.tons);
    let identified = format!("Sensors identified {}: a derelict, {size}", found.name);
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
    let mut far = room(&all[..2], 2, HOT, 9000);
    for _ in 0..200 {
        dead.tick();
        far.tick();
    }
    assert_eq!((progress(&dead), progress(&far)), (0, 0));
    let radar = Position::primary(HUNG.0 + 2, HUNG.1);
    assert_eq!(dead.ping(radar, AT_IT), Err(NO_POWER));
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
    let weak = engine.ping(radar(), AT_IT);
    assert!(weak.is_err(), "one reactor alone can't");
    banks(&mut engine, 4);
    engine.tick();
    let stored = |e: &GameEngine| e.base_level().batteries.values().sum::<u32>();
    let before = stored(&engine);
    assert_eq!(engine.ping(radar(), AT_IT), Ok(()));
    assert_eq!(progress(&engine), 0, "it is for the tick to do");
    engine.tick();
    assert!(stored(&engine) < before);
    let got = progress(&engine);
    assert_eq!(got, 1_000_000, "a narrow one tells all of it");
    assert!(engine.ping(radar(), AT_IT).is_err(), "cooling down");
    let wait = engine.radars()[0].wait;
    assert_eq!(wait, engine.defs().sensors.ping().unwrap().cooldown_ticks);
    for _ in 0..wait {
        assert!(engine.ping(radar(), AT_IT).is_err());
        engine.tick();
    }
    assert_eq!(progress(&engine), got, "no ping, nothing more");
    assert_eq!(engine.ping(radar(), AT_IT), Ok(()));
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
    engine.ping(radar(), AT_IT).unwrap();
    for _ in 0..50 {
        engine.tick();
    }
    let exposed = site(&engine).hostile_exposure;
    let emission = engine.defs().sensors.ping().unwrap().emission;
    assert_eq!(exposed, emission);
    assert_eq!(people(&engine), before);
    // Pinged the other way they hear nothing, and are not found.
    let mut away = room(&[TileKind::ActiveRadar], 2, DARK, 30);
    banks(&mut away, 4);
    away.sector_map_mut().get_mut(SITE).unwrap().kind = SiteKind::HostileOutpost;
    away.tick();
    let left = PingAim {
        angle: 49152,
        width: 120,
    };
    away.ping(radar(), left).unwrap();
    away.tick();
    assert_eq!((site(&away).hostile_exposure, progress(&away)), (0, 0));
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
fn crew_man_the_console_while_there_is_a_contact_to_work_out() {
    let mut engine = room(&[TileKind::Telescope], 2, HOT, 30);
    let who = crew(&mut engine, 4);
    let console = Position::primary(CONSOLE.0, CONSOLE.1);
    let sits = |e: &GameEngine| e.ecs.get::<WorkingOn>(who) == Some(&WorkingOn(console));
    for _ in 0..60 {
        engine.tick();
    }
    assert!(!sits(&engine), "nothing found, nothing to work out");
    set_progress(&mut engine, BLIP_AT);
    for _ in 0..100 {
        engine.tick();
    }
    let job = engine.ecs.get::<JobAssignment>(who).map(|j| j.job);
    assert_eq!(job, Some(JobKind::ManSensors { console }));
    assert!(sits(&engine));
    // Ten ticks have one listening in them.
    let gets = |e: &mut GameEngine| {
        set_progress(e, BLIP_AT);
        (0..10).for_each(|_| e.tick());
        progress(e) - BLIP_AT * 1000
    };
    let manned = gets(&mut engine);
    let mut nobody = room(&[TileKind::Telescope], 2, HOT, 30);
    nobody.tick();
    let alone = gets(&mut nobody);
    assert_eq!(manned, alone * 120 / 100);
    assert!(engine.ecs.get::<Practice>(who).is_some());
    // With its kind known there is nothing to sit there for.
    set_progress(&mut engine, ROUGH_AT);
    for _ in 0..10 {
        engine.tick();
    }
    assert!(engine.ecs.get::<WorkingOn>(who).is_none());
    assert!(engine.ecs.get::<JobAssignment>(who).is_none());
}

/// Sent there, someone keeps watch with nothing to work out: attacks are
/// seen earlier, and a ping tells more.
#[test]
fn a_watch_is_kept_by_order_and_is_worth_it() {
    let sensors = [TileKind::ActiveRadar];
    let ping = |watched: bool| {
        let mut engine = room(&sensors, 2, DARK, 30);
        banks(&mut engine, 4);
        engine.tick();
        if watched {
            keeps_watch(&mut engine, 0);
        }
        let sector = engine.grids().primary().sector;
        let warned = warning(&engine.ecs, engine.grids(), sector);
        let wide = PingAim { width: 60, ..AT_IT };
        engine.ping(radar(), wide).unwrap();
        engine.tick();
        (warned, progress(&engine))
    };
    let (alone, watched) = (ping(false), ping(true));
    assert_eq!(alone.0, 1200);
    assert!(watched.0 >= alone.0 * 125 / 100 && watched.1 >= alone.1 * 124 / 100);
}

/// A contact that takes long to work out.
fn hold_a_contact(engine: &mut GameEngine) {
    set_progress(engine, BLIP_AT);
}

#[test]
fn the_most_skilled_goes_to_the_console_not_the_nearest() {
    let mut engine = room(&[TileKind::Telescope], 2, HOT, 30);
    hold_a_contact(&mut engine);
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
    hold_a_contact(&mut engine);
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

/// Their job gone, or the player done with them, nobody is left sitting there.
#[test]
fn whoever_sits_there_without_a_job_gets_up_too() {
    let mut engine = room(&[TileKind::Telescope], 2, HOT, 30);
    hold_a_contact(&mut engine);
    let who = crew(&mut engine, 4);
    let shift = engine.defs().sensors.shift_ticks;
    let sits = |e: &GameEngine| e.ecs.get::<WorkingOn>(who).is_some();
    assert!((0..100).any(|_| {
        engine.tick();
        sits(&engine)
    }));
    crate::game::jobs::abort(&mut engine.ecs, who);
    assert!(sits(&engine));
    assert!((0..=shift).any(|_| {
        engine.tick();
        !sits(&engine)
    }));
}

#[test]
fn orders_send_them_to_a_console_and_away_from_it() {
    let mut engine = room(&[TileKind::Telescope], 2, HOT, 30);
    hold_a_contact(&mut engine);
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
    let part = site(&engine).scan_part;
    engine.ping(radar(), AT_IT).unwrap();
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
    assert!(site(&engine).hostile_exposure > 0 && part > 0);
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

/// How long the neighbourhood takes to be roughly known, with the demo's
/// sensors and someone always at the console: one or two days of what can
/// be heard, and a good part never without a ping.
#[test]
fn the_neighbourhood_takes_a_day_or_two_and_some_of_it_a_ping() {
    use crate::game::defs::Defs;
    use crate::game::sector::BodyId;
    const DAY: u32 = 14_400;
    let defs = Defs::builtin();
    let kinds = [TileKind::Telescope, TileKind::PassiveRadar];
    let (mut days, mut silent, mut all, mut far) = (Vec::new(), 0, 0, Vec::new());
    for seed in 0..40 {
        let map = SectorMap::generate(&defs.sectors, seed);
        for site in map
            .sites
            .iter()
            .skip(2)
            .filter(|s| s.kind != SiteKind::Orbit)
        {
            let away = map.distance(SectorId::HOME, site.id).unwrap();
            all += 1;
            if site.is_silent() {
                silent += 1;
                continue;
            }
            // The station's and the shuttle's.
            let of = kinds.map(|k| {
                defs.sensors
                    .heard(defs.sensors.of(k).unwrap(), site.signature, away)
            });
            let each = 2 * of.iter().sum::<u32>();
            let takes = (ROUGH_AT * 1000).checked_div(each).map(|n| n * 10);
            match site.by == BodyId::HOME_MOON {
                true => days.push(takes.unwrap_or(u32::MAX)),
                false => far.push(takes.unwrap_or(u32::MAX)),
            }
        }
    }
    days.sort_unstable();
    far.sort_unstable();
    let at = |v: &[u32], pct: usize| v[(v.len() - 1) * pct / 100] as f32 / DAY as f32;
    let said = format!(
        "near {:?}, far {:?}, silent {silent} of {all}",
        [10, 50, 90, 100].map(|p| at(&days, p)),
        [2, 10, 25, 50].map(|p| at(&far, p)),
    );
    assert!(
        (0.7..1.6).contains(&at(&days, 50)) && at(&days, 90) < 2.5,
        "{said}"
    );
    assert!((25..=42).contains(&(silent * 100 / all)), "{said}");
    assert!(at(&far, 2) > 1.5, "{said}");
}
