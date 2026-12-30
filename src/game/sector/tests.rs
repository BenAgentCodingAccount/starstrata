//! Tests of sectors: grids of different ones never meet, the belt, and a
//! ship's transit with everything aboard.

use super::belt::{self, pieces, BELT_SEED};
use super::transit::TOO_CLOSE;
use super::*;
use crate::game::defs::{Defs, Takes};
use crate::game::dock::{find_dock, undock};
use crate::game::grid::{GridOwner, GridTransform, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::game::power::fuel::ReactorFuel;
use crate::game::test_support::*;
use crate::game::world::{Decoration, Piloting, PlayerCommand, Richness};
use crate::game::{demo_scene::SHUTTLE_HELM, read};

const SHIP: GridId = GridId(1);
const BELT: SectorId = SectorId::ASTEROID_BELT;

/// The demo with the player at the undocked shuttle's helm, its corner at
/// tile `at` of its sector.
fn flown(at: (i64, i64)) -> GameEngine {
    let mut engine = GameEngine::new_demo_scene();
    undock(engine.grids_mut(), SHIP, |_| false).unwrap();
    place(&mut engine, at);
    // One reactor, so what it holds is all the fuel aboard.
    let (kept, _) = reactor(&engine);
    let others: Vec<Entity> = read::with::<Decoration>(&engine.ecs)
        .filter(|(e, _)| e.get::<Position>().unwrap().grid == SHIP && e.id() != kept)
        .map(|(e, _)| e.id())
        .collect();
    for other in others {
        engine.ecs.despawn(other);
    }
    let (hx, hy) = SHUTTLE_HELM;
    let player = engine.player().unwrap();
    engine.ecs.entity_mut(player).insert((
        Position::new(SHIP, hx, hy + 1, 0),
        Heading::N,
        Piloting::new(SHIP, 0, SHUTTLE_HELM),
    ));
    // Its engines find what power there is now.
    engine.tick();
    engine
}

fn place(engine: &mut GameEngine, (x, y): (i64, i64)) {
    let ship = engine.grids_mut().get_mut(SHIP).unwrap();
    ship.transform = GridTransform::at_tile(x, y, 0);
    ship.previous_transform = ship.transform;
}

/// Clear of everything in the home sector.
const FAR: (i64, i64) = (70, -40);

fn check(engine: &GameEngine, to: SectorId) -> Result<(), &'static str> {
    transit_check(&engine.ecs, engine.grids(), SHIP, to)
}

/// Engage for `to`, and be there: the way is as good as over.
fn go(engine: &mut GameEngine, to: SectorId) -> Option<&'static str> {
    engine.enqueue(PlayerCommand::Transit { to });
    engine.tick();
    let said = engine.take_notice();
    skip_the_way(engine);
    said
}

fn sector(engine: &GameEngine) -> SectorId {
    engine.grids().sector_of(SHIP)
}

/// What is left in the shuttle's reactor.
fn fuel(engine: &GameEngine) -> u32 {
    reactor(engine).1
}

fn reactor(engine: &GameEngine) -> (Entity, u32) {
    let aboard = |e: &bevy_ecs::world::EntityRef| e.get::<Position>().unwrap().grid == SHIP;
    let (e, _) = read::with::<Decoration>(&engine.ecs)
        .find(|(e, d)| d.kind == 1 && aboard(e))
        .unwrap();
    let left = crate::game::power::fuel::fuel_of(&engine.ecs, e.id());
    (e.id(), left.unwrap().0)
}

/// Everything on the shuttle: its id and tile.
fn aboard(engine: &GameEngine) -> Vec<(u64, Position)> {
    let mut found: Vec<_> = read::with::<PersistId>(&engine.ecs)
        .filter_map(|(e, id)| Some((id.0, *e.get::<Position>()?)))
        .filter(|(_, at)| at.grid == SHIP)
        .collect();
    found.sort_unstable_by_key(|f| f.0);
    found
}

fn asteroid_belt(seed: u64, richness: u16) -> Vec<(TileMap, GridTransform)> {
    belt::asteroid_belt(&Defs::builtin().sectors.asteroids, seed, richness)
}

/// How many pieces of `ore` the veins of `map` hold.
fn in_veins(map: &TileMap, ore: u16) -> u32 {
    let gives = Defs::builtin().sectors.asteroids.gives;
    let of = map.veins().tiles.values().filter(|v| v.ore == ore);
    of.map(|v| u32::from(gives.of(v.rich))).sum()
}

#[test]
fn every_asteroid_is_large_and_holds_enough_of_every_ore() {
    let defs = Defs::builtin();
    let def = &defs.sectors.asteroids;
    // The most of one refined material that anything is made of.
    let refined = |item| defs.refining.recipes.iter().any(|r| r.output.0 == item);
    let slots = defs.fabricator.recipes.iter().flat_map(|r| &r.slots);
    let slots = slots.filter(|s| match s.takes {
        Takes::Item(item) => refined(item),
        _ => true,
    });
    let most = slots.map(|s| s.count).max().unwrap();
    let mut uranium = Vec::new();
    for seed in 0..60 {
        let richness = 1 + (seed % 5) as u16;
        for (map, _) in asteroid_belt(seed, richness) {
            let holds = pieces(def, &map);
            assert!(
                (1000..=def.most(richness)).contains(&holds),
                "seed {seed}: {holds}"
            );
            let tiles = map.cells().0.iter().filter(|&&k| k != TileKind::Space);
            assert!((215..=275).contains(&tiles.count()), "seed {seed}");
            for vein in &def.veins {
                let there = in_veins(&map, vein.ore);
                assert!(
                    there >= u32::from(most),
                    "seed {seed}: {} {there}",
                    vein.name
                );
            }
            let main = map.veins().main.unwrap();
            let of = |ore| map.veins().tiles.values().filter(|v| v.ore == ore).count();
            let others = def.veins.iter().map(|v| v.ore).filter(|&o| o != main);
            assert!(others.map(of).max().unwrap() * 2 < of(main), "seed {seed}");
            if main != 168 {
                uranium.push(in_veins(&map, 168));
            }
        }
    }
    // Reactor fuel for the starting station, at two sheets a rod and ten
    // rods an hour: never under an hour, about two as a rule.
    uranium.sort_unstable();
    assert!(uranium[0] >= 22, "{uranium:?}");
    let middle = uranium[uranium.len() / 2];
    assert!((36..=56).contains(&middle), "{middle}");
}

#[test]
fn a_rich_field_has_more_rich_veins_and_more_of_the_rare_asteroids() {
    let count = |richness| {
        let (mut rich, mut rare) = (0, 0);
        for seed in 0..40 {
            for (map, _) in asteroid_belt(seed, richness) {
                let veins = map.veins();
                let is_rich = |v: &&crate::game::world::Vein| v.rich == Richness::Rich;
                rich += veins.tiles.values().filter(is_rich).count();
                rare += usize::from([96, 97, 98, 151, 168].contains(&veins.main.unwrap()));
            }
        }
        (rich, rare)
    };
    let (near, far) = (count(1), count(9));
    assert!(
        far.0 * 2 > near.0 * 3 && far.1 > near.1 * 3 / 2,
        "{near:?} {far:?}"
    );
}

#[test]
fn the_same_seed_makes_the_same_belt_clear_in_the_middle() {
    let belt = asteroid_belt(BELT_SEED, 3);
    let tiles = |b: &[(TileMap, GridTransform)]| -> Vec<_> {
        let all = b
            .iter()
            .map(|(m, t)| (m.cells().0.to_vec(), m.veins().clone(), *t));
        all.collect()
    };
    assert_eq!(tiles(&belt), tiles(&asteroid_belt(BELT_SEED, 3)));
    assert_ne!(tiles(&belt), tiles(&asteroid_belt(BELT_SEED + 1, 3)));
    for seed in 0..40 {
        let belt = asteroid_belt(seed, 3);
        assert_eq!(belt.len(), 5);
        for (map, at) in &belt {
            let half = i64::from(map.width()) * TILE / 2;
            let (x, y) = ((at.x + half) / TILE, (at.y + half) / TILE);
            assert!(x * x + y * y >= 38 * 38, "seed {seed}: ({x}, {y})");
        }
        // No two overlap, by their maps' squares.
        for (i, (a, ta)) in belt.iter().enumerate() {
            for (b, tb) in &belt[i + 1..] {
                let apart = |p: i64, q: i64, w: u16, v: u16| {
                    p + i64::from(w) * TILE <= q || q + i64::from(v) * TILE <= p
                };
                let (w, v) = (a.width(), b.width());
                assert!(
                    apart(ta.x, tb.x, w, v) || apart(ta.y, tb.y, w, v),
                    "seed {seed}"
                );
            }
        }
    }
}

#[test]
fn grids_of_different_sectors_pass_through_each_other() {
    // On a course north into the outpost.
    let run = |sector: SectorId| {
        let mut engine = flown((184, 108));
        engine.grids_mut().get_mut(SHIP).unwrap().sector = sector;
        let start = engine.grids().get(SHIP).unwrap().transform.y;
        for _ in 0..200 {
            engine.enqueue(PlayerCommand::Helm {
                forward: 1,
                strafe: 0,
                turn: 0,
            });
            engine.tick();
        }
        (start - engine.grids().get(SHIP).unwrap().transform.y) / TILE
    };
    assert!(run(SectorId::HOME) < 20, "stopped by the outpost");
    assert!(run(SectorId(1)) >= 20, "there is no outpost there");
}

#[test]
fn a_ship_docks_and_is_seen_only_in_its_own_sector() {
    let mut engine = GameEngine::new_demo_scene();
    undock(engine.grids_mut(), SHIP, |_| false).unwrap();
    assert!(find_dock(engine.grids(), SHIP).is_ok());
    engine.grids_mut().get_mut(SHIP).unwrap().sector = BELT;
    assert!(find_dock(engine.grids(), SHIP).is_err());
    // The view shows one sector's tiles and people.
    engine.release_player();
    engine.look_at_grid(GridId::PRIMARY);
    let ids = |e: &GameEngine| e.grids_to_look_at();
    assert_eq!(ids(&engine), [0, 2, 3, 1].map(GridId));
    let ship = engine.grids().get(SHIP).unwrap().transform;
    let (x, y) = ship.to_parent(7 * TILE + 1, 9 * TILE + 1);
    let under = engine.tile_at_point(x, y).map(|p| p.grid);
    assert_ne!(under, Some(SHIP));
    engine.look_at_grid(SHIP);
    assert!(engine.people_in_view().iter().all(|p| {
        let at = *engine.ecs.get::<Position>(p.who).unwrap();
        at.grid == SHIP
    }));
}

#[test]
fn a_shot_hits_only_what_is_in_its_sector() {
    use crate::game::guns::Projectile;
    // Westward along the station's corridor row, from outside its hull.
    let flies_on = |sector: SectorId| {
        let mut engine = GameEngine::new_demo_scene();
        undock(engine.grids_mut(), SHIP, |_| false).unwrap();
        place(&mut engine, (300, 300));
        let gun = engine.defs().items.iter().find(|i| i.gun.is_some());
        let shot = Projectile {
            sector,
            at: (120 * TILE, 90 * TILE + TILE / 2),
            level: 0,
            step: (-6 * TILE, 0),
            drift: (0, 0),
            flown: 0,
            aim: 30 * TILE,
            weapon: crate::game::guns::Weapon::Gun(gun.unwrap().id),
            shooter: 0,
            from: Position::new(SHIP, 7, 9, 0),
            aimed: None,
            meant: None,
            damage: 1000,
            range: 1000,
        };
        let shot = crate::game::spawn_with_id(&mut engine.ecs, shot);
        engine.tick();
        engine.ecs.get::<Projectile>(shot).is_some()
    };
    assert!(!flies_on(SectorId::HOME), "the sealed airlock stops it");
    assert!(flies_on(BELT), "there is no station there");
}

#[test]
fn the_drive_needs_distance_fuel_and_an_undocked_ship_of_the_players() {
    let mut engine = flown((122, 60));
    assert_eq!(check(&engine, BELT), Err(TOO_CLOSE));
    assert_eq!(check(&engine, SectorId::HOME), Err("Already there"));
    assert_eq!(check(&engine, SectorId(999)), Err("No such place"));
    assert_eq!(go(&mut engine, BELT), Some(TOO_CLOSE));
    assert_eq!(sector(&engine), SectorId::HOME);
    place(&mut engine, FAR);
    assert_eq!(check(&engine, BELT), Ok(()));
    let checks = engine.transit_checks();
    let belt = checks.iter().find(|c| c.to == BELT).unwrap();
    assert_eq!((belt.label.as_str(), belt.fuel), ("Asteroid Belt", 401));
    assert_eq!(belt.check, Ok(()));

    let cost = 401;
    let (tank, _) = reactor(&engine);
    engine.ecs.entity_mut(tank).insert(ReactorFuel(cost - 1));
    assert_eq!(check(&engine, BELT), Err("Not enough reactor fuel"));
    engine.ecs.entity_mut(tank).insert(ReactorFuel(cost));
    assert_eq!(check(&engine, BELT), Ok(()));

    engine.grids_mut().get_mut(SHIP).unwrap().owner = GridOwner::Neutral;
    assert_eq!(check(&engine, BELT), Err("Not your ship"));

    let docked = GameEngine::new_demo_scene();
    assert_eq!(check(&docked, BELT), Err("Undock first"));
    let mut nobody = GameEngine::new_demo_scene();
    let notice = go(&mut nobody, BELT);
    assert_eq!(notice, Some(crate::game::systems::TAKE_THE_HELM));
}

#[test]
fn the_drive_works_anywhere_twenty_tiles_clear_of_every_other_grid() {
    // The shuttle's hull is columns 2 to 12 of its map. A lone rock, a tile
    // wide, off its east side in the empty part of the sector.
    let ready = |gap: i64, turn: u16| {
        let mut engine = flown((1000, 1000));
        let rock = TileMap::filled(1, 1, TileKind::AsteroidRock);
        let at = GridTransform::at_tile(1012 + gap, 1009, turn);
        engine.grids_mut().spawn_grid(rock, at, true);
        check(&engine, BELT)
    };
    assert_eq!(ready(20, 0), Ok(()));
    assert_eq!(ready(19, 0), Err(TOO_CLOSE));
    assert_eq!(ready(2, 0), Err(TOO_CLOSE));
    // Its own empty margin and theirs don't count, and nor does a turn.
    let mut engine = flown((1000, 1000));
    let mut map = TileMap::filled(9, 9, TileKind::Space);
    map.set_tile(4, 4, TileKind::AsteroidRock).unwrap();
    let at = GridTransform::at_tile(1012 + 20 - 4, 1005, 0);
    engine.grids_mut().spawn_grid(map, at, true);
    assert_eq!(check(&engine, BELT), Ok(()));
    engine.grids_mut().get_mut(SHIP).unwrap().transform.x += TILE;
    assert_eq!(check(&engine, BELT), Err(TOO_CLOSE));
    // Close to the station's middle or far off, only the gap matters.
    let mut engine = flown((82, 20));
    assert_eq!(check(&engine, BELT), Ok(()), "just north of the station");
    place(&mut engine, (100_000, 0));
    assert_eq!(check(&engine, BELT), Ok(()));
}

#[test]
fn a_transit_takes_the_ship_and_everything_aboard_for_fuel() {
    let mut engine = flown(FAR);
    // A crew member and a stack of ore ride along.
    let crew = crate::game::test_support::station_crew(&engine)[0];
    engine
        .ecs
        .entity_mut(crew)
        .insert(Position::new(SHIP, 7, 9, 0));
    let ore = engine.defs().new_item(97, 4);
    crate::game::spawn_with_id(&mut engine.ecs, (Position::new(SHIP, 6, 9, 0), ore));
    let (before, cargo) = (fuel(&engine), aboard(&engine));
    let station = engine.grids().primary().transform;

    assert_eq!(go(&mut engine, BELT), Some("Under way"));
    assert_eq!(sector(&engine), BELT);
    assert_eq!(engine.view_grid().id, SHIP, "the pilot sees where they are");
    let after = aboard(&engine);
    let ids = |v: &[(u64, Position)]| v.iter().map(|f| f.0).collect::<Vec<_>>();
    assert_eq!(
        ids(&after),
        ids(&cargo),
        "the same things with the same ids"
    );
    assert!(engine.piloting().is_some());
    assert_eq!(engine.grids().primary().transform, station);
    assert_eq!(engine.grids().sector_of(GridId::PRIMARY), SectorId::HOME);
    // The drive's fuel, and two ticks' own burn.
    let cost = 401;
    assert_eq!(before - fuel(&engine), cost + 2);
    // It is there at once: nothing slides across the screen.
    let ship = engine.grids().get(SHIP).unwrap();
    assert_eq!(ship.drawn_transform(0), ship.transform);
    // Square in the middle, touching nothing.
    let map = &ship.level(0).unwrap().tile_map;
    let middle = (
        ship.transform.x + i64::from(map.width()) * TILE / 2,
        ship.transform.y + i64::from(map.height()) * TILE / 2,
    );
    assert_eq!((middle, ship.transform.angle), ((0, 0), 0));
    assert_eq!(check(&engine, SectorId::HOME), Ok(()), "clear of the rocks");
}

#[test]
fn a_ship_under_way_is_alone_and_moves_on_the_map() {
    let mut engine = flown(FAR);
    engine.enqueue(PlayerCommand::Transit { to: BELT });
    engine.tick();
    assert_eq!(engine.take_notice(), Some("Under way"));
    let on_the_way = sector(&engine);
    assert!(on_the_way.is_under_way());
    assert_eq!(engine.grids().in_sector(on_the_way).count(), 1);
    // The ends are far from each other; it goes from one to the other, the
    // fastest in the middle.
    let at = |engine: &GameEngine| {
        let map = engine.sector_map();
        map.distance(SectorId::HOME, sector(engine)).unwrap()
    };
    let long = engine.sector_map().trips[0].long;
    assert_eq!(long, 301);
    let mut seen = vec![at(&engine)];
    for _ in 0..3 {
        for _ in 0..long / 4 {
            engine.tick();
        }
        seen.push(at(&engine));
    }
    assert!(
        seen[1] < 6 && (13..17).contains(&seen[2]) && seen[3] > 24,
        "{seen:?}"
    );
    // The helm does nothing, and it docks and undocks nowhere.
    let was = engine.grids().get(SHIP).unwrap().transform;
    engine.enqueue(PlayerCommand::Helm {
        forward: 1,
        strafe: 0,
        turn: 0,
    });
    engine.tick();
    assert_eq!(engine.grids().get(SHIP).unwrap().transform, was);
    engine.enqueue(PlayerCommand::Undock);
    engine.tick();
    assert_eq!(engine.take_notice(), Some(super::UNDER_WAY));
    assert!(engine
        .helm_view()
        .unwrap()
        .place
        .starts_with("Under way to Asteroid Belt, 0:0"));
    // A save on the way goes on the same.
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).expect("loads");
    for _ in 0..long / 4 + 2 {
        engine.tick();
        loaded.tick();
    }
    assert_eq!(sector(&engine), BELT);
    assert!(engine.sector_map().trips.is_empty());
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
}

#[test]
fn a_ship_under_way_turns_round_for_nothing_and_as_often_as_it_likes() {
    let mut engine = flown(FAR);
    let turn = |engine: &mut GameEngine, to| {
        engine.enqueue(PlayerCommand::Transit { to });
        engine.tick();
        engine.take_notice()
    };
    turn(&mut engine, BELT);
    let tank = fuel(&engine);
    for _ in 0..99 {
        engine.tick();
    }
    assert_eq!(check(&engine, BELT), Err("On the way there"));
    let other = engine.sector_map().sites.iter().rfind(|s| s.id != BELT);
    let other = other.unwrap().id;
    assert!(check(&engine, other)
        .unwrap_err()
        .contains("only turn back"));
    assert_eq!(turn(&mut engine, SectorId::HOME), Some("Turned round"));
    assert_eq!(engine.sector_map().trips[0].left(), 99, "as far as it came");
    assert_eq!(turn(&mut engine, BELT), Some("Turned round"));
    assert_eq!(turn(&mut engine, SectorId::HOME), Some("Turned round"));
    for _ in 0..100 {
        engine.tick();
    }
    assert_eq!(sector(&engine), SectorId::HOME);
    assert!(tank - fuel(&engine) < 250, "only what its reactor burns");
}

#[test]
fn nobody_gets_off_under_way() {
    let mut engine = flown(FAR);
    let player = engine.player().unwrap();
    let lock = {
        let level = engine.grids().get(SHIP).unwrap().level(0).unwrap();
        let (x, y) = crate::game::demo_scene::SHUTTLE_PORT;
        assert_eq!(level.tile_map.tile(x, y), Some(TileKind::Airlock));
        Position::new(SHIP, x, y, 0)
    };
    let set = |engine: &mut GameEngine, sealed| {
        let level = engine.grids_mut().get_mut(SHIP).unwrap().level_mut(0);
        let state = crate::game::world::TileState::Airlock { sealed };
        level
            .unwrap()
            .tile_map
            .set_state(lock.x, lock.y, state)
            .unwrap();
    };
    // With someone in the airlock it stays where it is.
    let crew = crate::game::test_support::station_crew(&engine)[0];
    set(&mut engine, false);
    engine.ecs.entity_mut(crew).insert(lock);
    assert!(check(&engine, BELT).unwrap_err().contains("outside"));
    engine
        .ecs
        .entity_mut(crew)
        .insert(Position::new(SHIP, 7, 9, 0));
    assert_eq!(check(&engine, BELT), Ok(()));
    engine.enqueue(PlayerCommand::Transit { to: BELT });
    engine.tick();
    let is_shut = |engine: &GameEngine| {
        let level = engine.grids().get(SHIP).unwrap().level(0).unwrap();
        level.tile_map.is_blocked(lock.x, lock.y)
    };
    assert!(is_shut(&engine), "shut as it sets off");
    set(&mut engine, false);
    engine.tick();
    assert!(is_shut(&engine), "and again, whatever opened it");
    let grids = engine.grids();
    assert!(!crate::game::spacewalk::through_lock(
        grids,
        engine.defs(),
        lock
    ));
    // By hand it says why not.
    let inside = Heading::ALL.into_iter().find_map(|way| {
        let (x, y) = lock.faced(way)?;
        let map = &grids.get(SHIP)?.level(0)?.tile_map;
        (map.tile(x, y)? != TileKind::Space && !map.is_blocked(x, y))
            .then_some((lock.with_xy(x, y), way.turned(2)))
    });
    let (at, way) = inside.unwrap();
    engine
        .ecs
        .entity_mut(player)
        .remove::<Piloting>()
        .insert((at, way));
    engine.enqueue(PlayerCommand::Interact);
    engine.tick();
    assert_eq!(engine.take_notice(), Some(super::UNDER_WAY));
}

#[test]
fn an_arrival_that_is_taken_moves_over() {
    let mut engine = flown(FAR);
    let rock = TileMap::filled(6, 6, TileKind::AsteroidRock);
    let blocker = GridTransform::at_tile(-3, -3, 0);
    let grids = engine.grids_mut();
    let id = grids.spawn_grid(rock, blocker, true);
    grids.get_mut(id).unwrap().sector = BELT;
    assert_eq!(go(&mut engine, BELT), Some("Under way"));
    let ship = engine.grids().get(SHIP).unwrap().transform;
    let far = (ship.x + 7 * TILE).abs().max((ship.y + 9 * TILE).abs());
    assert!((8 * TILE..40 * TILE).contains(&far), "{ship:?}");
    // Free to fly off, whichever way.
    let before = ship.y;
    engine.enqueue(PlayerCommand::Helm {
        forward: 1,
        strafe: 0,
        turn: 0,
    });
    engine.tick();
    assert!(engine.grids().get(SHIP).unwrap().transform.y < before);
}

#[test]
fn a_ship_docked_to_it_goes_too() {
    let mut engine = flown(FAR);
    // A copy of the shuttle, on the port of the first.
    let map = crate::game::demo_scene::build_demo_shuttle();
    let pod = engine
        .grids_mut()
        .spawn_grid(map, GridTransform::IDENTITY, false);
    let port = crate::game::demo_scene::SHUTTLE_PORT;
    let link = crate::game::dock::find_dock;
    let ship = engine.grids().get(SHIP).unwrap().transform;
    // Turned about, its port faces the shuttle's from the west.
    let twin = engine.grids_mut().get_mut(pod).unwrap();
    twin.transform = GridTransform {
        x: ship.x + (2 * i64::from(port.0)) * TILE,
        y: ship.y + (2 * i64::from(port.1) + 1) * TILE,
        angle: 32768,
        level: 0,
    };
    let found = link(engine.grids(), pod).expect("port to port");
    assert_eq!(found.parent.grid, SHIP);
    crate::game::dock::dock(engine.grids_mut(), pod).unwrap();
    assert_eq!(go(&mut engine, BELT), Some("Under way"));
    assert_eq!(engine.grids().sector_of(pod), BELT);
    assert!(engine.grids().docks.parent_link(pod).is_some());
    let loaded = GameEngine::from_sim_state(&engine.sim_state()).expect("loads");
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
}

#[test]
fn a_transit_replays_and_saves_the_same() {
    let run = || {
        let mut engine = flown(FAR);
        go(&mut engine, BELT);
        engine
    };
    let (mut a, b) = (run(), run());
    assert_eq!(a.canonical_hash(), b.canonical_hash());
    let mut loaded = GameEngine::from_sim_state(&a.sim_state()).expect("loads");
    assert_eq!(loaded.canonical_hash(), a.canonical_hash());
    // Looking elsewhere changes nothing: every sector ticks.
    a.release_player();
    loaded.release_player();
    a.look_at_grid(GridId::PRIMARY);
    loaded.look_at_grid(SHIP);
    for _ in 0..100 {
        a.tick();
        loaded.tick();
    }
    assert_ne!(a.view_grid().sector, loaded.view_grid().sector);
    assert_eq!(loaded.canonical_hash(), a.canonical_hash());
}

#[test]
fn a_save_with_a_wrong_sector_is_refused() {
    let state = GameEngine::new_demo_scene().sim_state();
    let load = |state| GameEngine::from_sim_state(&state).err().map(|e| e.0);
    let mut nowhere = state.clone();
    nowhere.grids[2].sector = SectorId(777);
    assert!(load(nowhere).unwrap().contains("sector 777"));
    let mut split = state;
    split.grids[1].sector = BELT;
    assert!(load(split).unwrap().contains("different sectors"));
}

/// A rock of nobody's, `w` tiles of `kind` in a row, its corner at `at`.
fn rock(engine: &mut GameEngine, w: u16, kind: TileKind, at: (i64, i64)) -> GridId {
    let mut map = TileMap::filled(w, 1, kind);
    map.set_underlay(crate::game::world::Underlay::Space);
    let at = GridTransform::at_tile(at.0, at.1, 0);
    let id = engine.grids_mut().spawn_grid(map, at, true);
    engine.grids_mut().get_mut(id).unwrap().owner = GridOwner::Neutral;
    id
}

fn mine_out(engine: &mut GameEngine, id: GridId, columns: std::ops::Range<u16>) {
    let grid = engine.grids_mut().get_mut(id).unwrap();
    let map = &mut grid.level_mut(0).unwrap().tile_map;
    for x in columns {
        map.set_tile(x, 0, TileKind::Space).unwrap();
    }
}

#[test]
fn a_rock_mined_away_blocks_less_shows_farther_and_is_gone_at_the_last_tile() {
    let mut engine = flown((1000, 1000));
    // Its hull ends at column 12: the rock's first tile is 10 off.
    let id = rock(&mut engine, 30, TileKind::OreVein, (1022, 1005));
    let seen = |engine: &GameEngine| {
        let contacts = engine.helm_view().unwrap().contacts;
        let found = contacts.into_iter().find(|c| c.name == "Asteroid");
        found.map(|c| (c.distance, c.blocks_jump))
    };
    assert_eq!(seen(&engine), Some((10, true)));
    assert_eq!(check(&engine, BELT), Err(TOO_CLOSE));
    mine_out(&mut engine, id, 0..9);
    assert_eq!(seen(&engine), Some((19, true)));
    assert_eq!(check(&engine, BELT), Err(TOO_CLOSE));
    mine_out(&mut engine, id, 9..10);
    assert_eq!(seen(&engine), Some((20, false)));
    assert_eq!(check(&engine, BELT), Ok(()));
    engine.tick();
    assert!(engine.grids().get(id).is_some(), "some of it is left");
    mine_out(&mut engine, id, 10..30);
    assert_eq!(seen(&engine), None, "off the display at once");
    engine.tick();
    assert!(engine.grids().get(id).is_none());
    let next = engine.grids().next_id();
    assert!(next > id, "its number is not used again");
}

#[test]
fn everything_that_blocks_the_jump_is_on_the_display() {
    let mut engine = flown((1000, 1000));
    for i in 0..8 {
        rock(
            &mut engine,
            1,
            TileKind::AsteroidRock,
            (1020 + i, 1000 + 2 * i),
        );
    }
    let contacts = engine.helm_view().unwrap().contacts;
    let blocking = contacts.iter().filter(|c| c.blocks_jump).count();
    assert_eq!((blocking, contacts.len()), (8, 8), "past the usual few");
}

#[test]
fn whoever_held_on_to_a_rock_drifts_and_what_lies_on_it_is_kept() {
    let mut engine = flown((1000, 1000));
    let id = rock(&mut engine, 3, TileKind::AsteroidRock, (1100, 1000));
    let who = crate::game::test_support::station_crew(&engine)[0];
    let at = Position::new(id, 1, 0, 0);
    engine.ecs.entity_mut(who).insert(at);
    let ore = engine.defs().new_item(97, 4);
    let ore = crate::game::spawn_with_id(&mut engine.ecs, (at, ore));
    mine_out(&mut engine, id, 0..3);
    engine.tick();
    let adrift = engine
        .ecs
        .get::<crate::game::spacewalk::drift::Drifting>(who);
    assert_eq!(
        adrift.map(|d| (d.x, d.y)),
        Some((1101 * TILE + TILE / 2, 1000 * TILE + TILE / 2))
    );
    assert!(engine.grids().get(id).is_some(), "the ore still lies there");
    // Something else is there when the ore goes, and somebody lands.
    let more = engine.defs().new_item(97, 1);
    let more = crate::game::spawn_with_id(&mut engine.ecs, (at, more));
    let other = crate::game::test_support::station_crew(&engine)[0];
    engine.ecs.entity_mut(other).insert(at);
    engine.ecs.despawn(ore);
    engine.tick();
    assert!(engine.grids().get(id).is_some(), "more ore lies there");
    assert!(engine.ecs.get::<Position>(other).is_none(), "adrift too");
    engine.ecs.despawn(more);
    engine.tick();
    assert!(engine.grids().get(id).is_none());
}

#[test]
fn a_field_mined_out_is_not_made_again() {
    let mut engine = flown(FAR);
    assert_eq!(go(&mut engine, BELT), Some("Under way"));
    let in_belt = |e: &GameEngine| e.grids().in_sector(BELT).filter(|g| g.id != SHIP).count();
    assert!(in_belt(&engine) > 0);
    let rocks: Vec<GridId> = (engine.grids().in_sector(BELT))
        .map(|g| g.id)
        .filter(|&g| g != SHIP)
        .collect();
    for id in rocks {
        let grid = engine.grids_mut().get_mut(id).unwrap();
        for (_, level) in grid.levels.iter_mut() {
            let (w, h) = (level.tile_map.width(), level.tile_map.height());
            for (x, y) in (0..h).flat_map(|y| (0..w).map(move |x| (x, y))) {
                level.tile_map.set_tile(x, y, TileKind::Space).unwrap();
            }
        }
    }
    engine.tick();
    assert_eq!(in_belt(&engine), 0);
    assert_eq!(go(&mut engine, SectorId::HOME), Some("Under way"));
    place(&mut engine, FAR);
    assert_eq!(go(&mut engine, BELT), Some("Under way"));
    assert_eq!(in_belt(&engine), 0);
}
