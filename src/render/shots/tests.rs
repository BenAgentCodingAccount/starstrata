//! Shots on screen, from the simulation's traces.

use std::time::{Duration, Instant};

use super::{ShotEffects, FLASH_TIME, MARK_TIME, MAX_MARKS};
use crate::game::guns::trace::ShotTraces;
use crate::game::guns::{ShotEnd, ShotTrace, Weapon};
use crate::game::world::{Position, TileKind, TileMap};
use crate::game::{GameEngine, Grids, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::render::snapshot::{build_snapshot, Dab, RenderSnapshot, SpriteId};
use crate::render::sprite_registry::{Effect, SpriteRegistry};

const PISTOL: u16 = 85;
const TASER: u16 = 86;
const DART_GUN: u16 = 87;
const TICK: Duration = Duration::from_millis(100);
const HALF: u32 = 32768;

/// A dark 20 by 10 floor, walled at x = 12.
fn room() -> GameEngine {
    let mut map = TileMap::filled(20, 10, TileKind::Floor);
    for y in 0..10 {
        map.set_tile(12, y, TileKind::Wall).unwrap();
    }
    GameEngine::new(map)
}

/// The middle of tile `(x, y)`.
fn mid(x: i64, y: i64) -> (i64, i64) {
    (x * TILE + TILE / 2, y * TILE + TILE / 2)
}

/// A shot fired from (5, 5) to the east, 4 tiles this tick.
fn fired(gun: u16) -> ShotTrace {
    ShotTrace {
        weapon: Weapon::Gun(gun),
        sector: crate::game::sector::SectorId::HOME,
        level: 0,
        from: mid(5, 5),
        to: mid(9, 5),
        until: 65536,
        drift: (0, 0),
        fired: Some(Position::primary(5, 5)),
        end: None,
    }
}

/// A shot that hits the wall at (12, 5) half way through the tick.
fn at_the_wall(gun: u16) -> ShotTrace {
    ShotTrace {
        from: mid(9, 5),
        to: (12 * TILE, 5 * TILE + TILE / 2),
        until: HALF,
        fired: None,
        end: Some(ShotEnd::Tile(Position::primary(12, 5))),
        ..fired(gun)
    }
}

/// The effects after a tick in which `traces` happened.
fn after(engine: &mut GameEngine, traces: Vec<ShotTrace>, now: Instant) -> ShotEffects {
    let mut effects = ShotEffects::default();
    engine.ecs.insert_resource(ShotTraces(traces));
    effects.tick(engine, now, TICK);
    effects
}

fn frame(effects: &ShotEffects, engine: &GameEngine, blend: u32, now: Instant) -> RenderSnapshot {
    let mut snapshot = build_snapshot(engine);
    effects.apply(&mut snapshot, engine, blend, now);
    snapshot
}

fn light(snapshot: &RenderSnapshot, x: usize, y: usize) -> u8 {
    snapshot.light[y * snapshot.width as usize + x]
}

fn picture(engine: &GameEngine, effect: Effect) -> Option<SpriteId> {
    Some(SpriteRegistry::new(engine.defs()).effect(effect))
}

/// The bolt: the last thing drawn.
fn bolt(snapshot: &RenderSnapshot) -> Dab {
    *snapshot.shots.last().expect("a shot shows")
}

#[test]
fn a_bolt_glides_through_the_tick_and_shines() {
    let mut engine = room();
    let now = Instant::now();
    let effects = after(&mut engine, vec![fired(PISTOL)], now);
    let shown = bolt(&frame(&effects, &engine, HALF, now + TICK / 2));
    assert_eq!((shown.at, shown.angle), (mid(7, 5), 0));
    assert!(shown.glow);
    assert!(effects.animating(now));
}

#[test]
fn a_muzzle_flash_lights_the_room_but_not_past_the_wall_and_only_briefly() {
    let mut engine = room();
    let now = Instant::now();
    let effects = after(&mut engine, vec![fired(PISTOL)], now);
    let lit = frame(&effects, &engine, 0, now);
    assert_eq!((light(&lit, 5, 5), light(&lit, 7, 5)), (10, 8));
    assert!(light(&lit, 12, 5) > 0, "the wall itself is lit");
    assert_eq!(light(&lit, 13, 5), 0, "not what is behind it");
    assert_ne!(lit.light_hue[5 * 20 + 5], [255; 3]);
    let later = frame(&effects, &engine, 65536, now + FLASH_TIME);
    assert_eq!(light(&later, 5, 5), 0);
}

#[test]
fn a_taser_bolt_lights_its_way_and_a_dart_lights_nothing() {
    let now = Instant::now();
    let mut engine = room();
    let effects = after(&mut engine, vec![fired(TASER)], now);
    let shown = frame(&effects, &engine, HALF, now + FLASH_TIME);
    assert_eq!(light(&shown, 7, 5), 6);

    let effects = after(&mut engine, vec![fired(DART_GUN)], now);
    let shown = frame(&effects, &engine, HALF, now);
    assert!(!bolt(&shown).glow);
    assert!(shown.light.iter().all(|&l| l == 0));
}

#[test]
fn a_turrets_laser_shines_and_scorches_what_it_hits() {
    let now = Instant::now();
    let mut engine = room();
    let laser = |shot: ShotTrace| ShotTrace {
        weapon: Weapon::LaserTurret,
        ..shot
    };
    let effects = after(&mut engine, vec![laser(fired(PISTOL))], now);
    let shown = frame(&effects, &engine, HALF, now + FLASH_TIME);
    assert!(bolt(&shown).glow && light(&shown, 7, 5) > 0);
    let effects = after(&mut engine, vec![laser(at_the_wall(PISTOL))], now);
    let shown = frame(&effects, &engine, 65536, now + TICK);
    let marks: Vec<_> = shown.marks.iter().map(|m| m.picture).collect();
    assert_eq!(marks, [picture(&engine, Effect::Scorch)]);
}

#[test]
fn a_bullet_leaves_a_hole_in_the_wall_that_goes_with_the_wall_or_time() {
    let mut engine = room();
    let now = Instant::now();
    let effects = after(&mut engine, vec![at_the_wall(PISTOL)], now);
    assert!(frame(&effects, &engine, 0, now).marks.is_empty());

    let hit = now + TICK / 2;
    let shown = frame(&effects, &engine, HALF, hit + Duration::from_millis(50));
    let hole = shown.marks.last().expect("a hole");
    assert_eq!(hole.picture, picture(&engine, Effect::BulletHole));
    assert_eq!(
        (hole.at.0.div_euclid(TILE), hole.at.1.div_euclid(TILE)),
        (12, 5)
    );
    assert!(shown.shots.iter().any(|d| d.glow), "sparks");
    for effect in [Effect::Sparks, Effect::Dust] {
        let wanted = picture(&engine, effect);
        assert!(
            shown.shots.iter().any(|d| d.picture == wanted),
            "{effect:?}"
        );
    }
    assert!(
        shown.shots.iter().all(|d| d.at.0 <= 12 * TILE),
        "thrown back"
    );

    let late = frame(&effects, &engine, 65536, hit + MARK_TIME);
    assert!(late.marks.is_empty() && late.shots.is_empty());

    let mut grids = engine.ecs.resource_mut::<Grids>();
    let map = &mut grids.primary_mut().level_mut(0).unwrap().tile_map;
    map.set_tile(12, 5, TileKind::Floor).unwrap();
    let broken = frame(&effects, &engine, 65536, hit + TICK);
    assert!(broken.marks.is_empty());
}

#[test]
fn a_taser_scorches_a_wall_and_a_dart_leaves_nothing() {
    for (gun, left) in [(TASER, true), (DART_GUN, false)] {
        let mut engine = room();
        let now = Instant::now();
        let effects = after(&mut engine, vec![at_the_wall(gun)], now);
        let shown = frame(&effects, &engine, 65536, now + TICK);
        let marks: Vec<_> = shown.marks.iter().map(|m| m.picture).collect();
        let scorch = picture(&engine, Effect::Scorch);
        assert_eq!(marks, if left { vec![scorch] } else { vec![] });
    }
}

#[test]
fn a_bullet_draws_blood_and_a_taser_or_dart_does_not() {
    for (gun, stains) in [(PISTOL, true), (TASER, false), (DART_GUN, false)] {
        let mut engine = room();
        let now = Instant::now();
        let hit = ShotTrace {
            sector: crate::game::sector::SectorId::HOME,
            end: Some(ShotEnd::Person(Position::primary(9, 5))),
            ..fired(gun)
        };
        let effects = after(&mut engine, vec![hit], now);
        let shown = frame(&effects, &engine, 65536, now + TICK);
        assert_eq!(!shown.marks.is_empty(), stains, "gun {gun}");
    }
}

#[test]
fn a_shot_on_another_level_does_not_show() {
    let mut engine = room();
    let now = Instant::now();
    let above = ShotTrace {
        sector: crate::game::sector::SectorId::HOME,
        level: 1,
        fired: None,
        ..fired(PISTOL)
    };
    let effects = after(&mut engine, vec![above], now);
    assert!(frame(&effects, &engine, HALF, now).shots.is_empty());
}

#[test]
fn old_marks_make_room_and_everything_comes_to_rest() {
    let mut engine = room();
    let now = Instant::now();
    let many = vec![at_the_wall(PISTOL); MAX_MARKS + 9];
    let mut effects = after(&mut engine, many, now);
    assert_eq!(effects.marks.len(), MAX_MARKS);
    engine.ecs.insert_resource(ShotTraces::default());
    let later = now + Duration::from_secs(2);
    effects.tick(&engine, later, TICK);
    assert!(!effects.animating(later));
}

#[test]
fn nothing_shot_leaves_the_frame_as_it_was() {
    let engine = room();
    let shown = frame(&ShotEffects::default(), &engine, 0, Instant::now());
    assert_eq!(shown, build_snapshot(&engine));
}
