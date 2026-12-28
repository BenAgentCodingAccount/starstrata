//! What the station and the shuttle start fitted out with: sensors and
//! mining modules that work, guns with their ammunition, painted floors,
//! and a way to all of it.

use super::*;
use crate::game::defs::{Defs, GunFeed};
use crate::game::grid::{GridId, GridTransform, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::game::pathfinding::find_path_across;
use crate::game::sector::SectorId;
use crate::game::world::Marking;

const SHIP: GridId = GridId(1);

/// Where every sensor and mining module is.
fn modules() -> Vec<(Position, TileKind)> {
    let station = STATION_SENSORS.map(|(kind, (x, y))| (Position::primary(x, y), kind));
    let ship = SHUTTLE_SENSORS.iter().chain(&SHUTTLE_MINING);
    let ship = ship.map(|&(kind, (x, y))| (Position::new(SHIP, x, y, 0), kind));
    station.into_iter().chain(ship).collect()
}

#[test]
fn every_sensor_and_mining_module_hangs_and_has_power() {
    let mut engine = GameEngine::new_demo_scene();
    engine.grids_mut().get_mut(SHIP).unwrap().mining_on = true;
    engine.tick();
    engine.tick();
    for (at, kind) in modules() {
        let level = engine.grids().get(at.grid).unwrap().level(0).unwrap();
        let map = &level.tile_map;
        assert_eq!(map.tile(at.x, at.y), Some(kind), "{at:?}");
        let facing = map.heading(at.x, at.y);
        let hangs = crate::game::mining::hangs(engine.defs(), map, (at.x, at.y), facing);
        assert!(hangs, "{kind:?} at {at:?}");
        assert!(level.power.powered.contains(&(at.x, at.y)), "{kind:?}");
        for net in &level.power.networks {
            assert!(net.demand <= net.supply, "{} of {}", net.demand, net.supply);
        }
    }
}

#[test]
fn both_active_radars_can_ping_once_the_batteries_have_charged() {
    let mut engine = GameEngine::new_demo_scene();
    for _ in 0..200 {
        engine.tick();
    }
    let radars = modules().into_iter();
    for (at, _) in radars.filter(|m| m.1 == TileKind::ActiveRadar) {
        let level = engine.grids().get(at.grid).unwrap().level(0).unwrap();
        let check = crate::game::sensors::ping_check(level, engine.defs(), (at.x, at.y));
        assert_eq!(check, Ok(()), "{at:?}");
    }
}

#[test]
fn the_shuttles_own_modules_mine_a_rock() {
    let mut engine = GameEngine::new_demo_scene();
    let mut rock = TileMap::filled(9, 3, TileKind::AsteroidRock);
    rock.set_underlay(Underlay::Space);
    let grids = engine.grids_mut();
    crate::game::dock::undock(grids, SHIP, |_| false).expect("undocks");
    let there = GridTransform::at_tile(500, 500, 0);
    let rock = grids.spawn_grid(rock, there, true);
    grids.get_mut(rock).unwrap().sector = SectorId::ASTEROID_BELT;
    // Its nose two tiles below the rock.
    let ship = grids.get_mut(SHIP).unwrap();
    ship.sector = SectorId::ASTEROID_BELT;
    ship.transform = GridTransform {
        x: there.x - 3 * TILE,
        y: there.y + 4 * TILE,
        ..ship.transform
    };
    ship.previous_transform = ship.transform;
    ship.mining_on = true;
    for _ in 0..150 {
        engine.tick();
    }
    let ore = |x: u16| {
        let lying = crate::game::read::with::<Item>(&engine.ecs);
        let at = |e: &bevy_ecs::world::EntityRef| e.get::<Position>().copied();
        lying
            .filter(|(e, _)| at(e) == Some(Position::new(SHIP, x, 3, 0)))
            .count()
    };
    assert!(
        ore(3) > 0 && ore(11) > 0,
        "ore in both of the cockpit's corners"
    );
}

#[test]
fn there_is_a_way_from_the_corridor_to_everything() {
    let engine = GameEngine::new_demo_scene();
    let (grids, defs) = (engine.grids(), engine.defs());
    let start = Position::primary(90, 90);
    let mut lost = Vec::new();
    for grid in grids.iter().take(2) {
        for (z, level) in grid.levels.iter() {
            let map = &level.tile_map;
            for (x, y) in (0..map.height()).flat_map(|y| (0..map.width()).map(move |x| (x, y))) {
                let at = Position::new(grid.id, x, y, z);
                let stand = matches!(map.tile(x, y), Some(TileKind::Floor | TileKind::Bunk));
                let taken = crate::game::objects::object_at(&engine.ecs, at).is_some();
                // Every third tile is plenty: none is a room of its own.
                if stand && !taken && (x + y) % 3 == 0 {
                    lost.extend(
                        find_path_across(grids, defs, start, at)
                            .is_none()
                            .then_some(at),
                    );
                }
            }
        }
    }
    assert!(lost.is_empty(), "no way to {lost:?}");
}

#[test]
fn every_kind_of_gun_is_about_with_what_it_fires() {
    let defs = Defs::builtin();
    let lying: Vec<u16> = LYING.iter().map(|l| l.2).collect();
    let stocked: Vec<u16> = STOCK.iter().map(|s| s.2).collect();
    for item in defs.items.iter() {
        let Some(gun) = &item.gun else { continue };
        assert!(lying.contains(&item.id), "{} lies out", item.name);
        if let Some(feed) = gun.feed.item() {
            assert!(stocked.contains(&feed), "{}'s ammunition", item.name);
        } else {
            assert!(matches!(gun.feed, GunFeed::Own { .. }));
        }
    }
}

#[test]
fn rooms_are_bordered_and_airlocks_striped() {
    let engine = GameEngine::new_demo_scene();
    let marking = |x: u16, y: u16| -> Marking {
        let paint = engine.tile_map().paint(x, y);
        paint.marking.expect("a marking")
    };
    let corner = marking(97, 79);
    assert_eq!(corner.turn, Heading::N);
    assert_eq!(corner.color, marking(102, 79).color, "one colour a room");
    assert_ne!(corner.pattern, marking(102, 79).pattern);
    assert_eq!(
        marking(STATION_PORT.0 - 1, 90).pattern,
        marking(63, 90).pattern
    );
    assert!(engine.tile_map().paint(102, 82).floor.is_some(), "medbay");
    assert!(engine.tile_map().paint(110, 85).is_plain(), "bare deck");
}

/// The suit rooms' automatic airlocks: a switch empties it into the pipes,
/// then unseals the way out; the other switch seals it, fills it, and only
/// then opens the door.
#[test]
fn the_suit_rooms_airlocks_work_by_themselves() {
    use crate::game::demo_scene::airlock::{EVA_ROOM, SUIT_ROOM};
    works_by_itself(SUIT_ROOM, (65, 90));
    works_by_itself(EVA_ROOM, (121, 95));
}

/// `lock` lets out and in again twice, its room's air read at `middle`.
fn works_by_itself(lock: crate::game::demo_scene::airlock::Automatic, middle: (u16, u16)) {
    let (inner, outer) = (lock.inner, lock.outer);
    use crate::game::switching::is_on;
    let mut engine = GameEngine::new_demo_scene();
    let open = |engine: &GameEngine, (x, y)| is_on(engine.tile_map(), x, y);
    let kpa = |engine: &GameEngine| {
        let mix = engine.base_level().atmos.mix(middle.0, middle.1);
        mix.pressure_pa() / 1000
    };
    let until = |engine: &mut GameEngine, door| {
        for tick in 0..1200 {
            let ways = (open(engine, inner), open(engine, outer));
            assert!(ways != (true, true), "never both");
            if open(engine, door) {
                return tick;
            }
            engine.tick();
        }
        panic!("{door:?} never opened: {} kPa", kpa(engine));
    };
    for _ in 0..20 {
        engine.tick();
    }
    assert!(!open(&engine, outer));
    let at = |i: usize| Position::primary(lock.switches[i].0 .0, lock.switches[i].0 .1);
    for _ in 0..2 {
        engine.switch_machine(at(0), true);
        for _ in 0..5 {
            engine.tick();
        }
        assert!(!open(&engine, inner), "shut first");
        let took = until(&mut engine, outer);
        println!("emptied in {took}");
        assert!(kpa(&engine) < 6);
        engine.switch_machine(at(1), true);
        for _ in 0..5 {
            engine.tick();
        }
        assert!(!open(&engine, outer), "sealed at once");
        let took = until(&mut engine, inner);
        println!("filled in {took}");
        assert!(kpa(&engine) > 85);
        for i in [0, 1] {
            engine.switch_machine(at(i), false);
        }
        for _ in 0..5 {
            engine.tick();
        }
    }
}
