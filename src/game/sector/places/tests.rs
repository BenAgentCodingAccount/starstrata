//! Flying to every kind of site there is, and what is made there.

use super::super::sites::{IntelLevel, SCANNED};
use super::super::transit::NOT_SCANNED;
use super::super::BodyId;
use super::*;
use crate::game::defs::Defs;
use crate::game::demo_scene::SHUTTLE_HELM;
use crate::game::dock::undock;
use crate::game::equipment::Contents;
use crate::game::power::fuel::fuel_of;
use crate::game::test_support::*;
use crate::game::world::{Decoration, Piloting, PlayerCommand};

const SHIP: GridId = GridId(1);

/// A game on the map of `seed`, the player at the helm of the shuttle,
/// clear of everything.
fn flown(seed: u64) -> GameEngine {
    let mut engine = GameEngine::new_game(Defs::builtin().clone(), seed);
    undock(engine.grids_mut(), SHIP, |_| false).unwrap();
    let ship = engine.grids_mut().get_mut(SHIP).unwrap();
    ship.transform = GridTransform::at_tile(70, -40, 0);
    let (hx, hy) = SHUTTLE_HELM;
    let player = engine.player().unwrap();
    engine.ecs.entity_mut(player).insert((
        Position::new(SHIP, hx, hy + 1, 0),
        Heading::N,
        Piloting::new(SHIP, 0, SHUTTLE_HELM),
    ));
    engine
}

fn go(engine: &mut GameEngine, to: SectorId) -> Option<&'static str> {
    engine.enqueue(PlayerCommand::Transit { to });
    engine.tick();
    let said = engine.take_notice();
    skip_the_way(engine);
    said
}

/// Off to one side, clear of whatever is there.
fn get_clear(engine: &mut GameEngine) {
    let ship = engine.grids_mut().get_mut(SHIP).unwrap();
    ship.transform = GridTransform::at_tile(0, -300, 0);
}

fn fuel(engine: &GameEngine) -> u32 {
    read::with::<Decoration>(&engine.ecs)
        .filter(|(e, _)| e.get::<Position>().is_some_and(|p| p.grid == SHIP))
        .find_map(|(e, _)| fuel_of(&engine.ecs, e.id()))
        .unwrap()
        .0
}

/// The last of `kind` round home.
fn of_kind(engine: &GameEngine, kind: SiteKind) -> SectorId {
    let map = engine.sector_map();
    let near = |s: &&SectorSite| s.kind == kind && s.by == BodyId::HOME_MOON;
    map.sites.iter().rfind(near).unwrap().id
}

fn grids_at(engine: &GameEngine, id: SectorId) -> Vec<&crate::game::grid::Grid> {
    engine
        .grids()
        .in_sector(id)
        .filter(|g| g.id != SHIP)
        .collect()
}

#[test]
fn a_ship_goes_to_every_resolved_site_and_back_for_fuel_by_distance() {
    for kind in [
        SiteKind::AsteroidField,
        SiteKind::Derelict,
        SiteKind::DistressBeacon,
        SiteKind::HostileOutpost,
    ] {
        let mut engine = flown(11);
        let to = of_kind(&engine, kind);
        engine.sector_map_mut().get_mut(to).unwrap().resolve();
        assert!(grids_at(&engine, to).is_empty(), "nothing there yet");
        let def = &engine.defs().sectors;
        let ticks = engine.sector_map().trip(def, SectorId::HOME, to).unwrap();
        let cost = def.trip.fuel + def.trip.fuel_per_tick * ticks;
        let checks = engine.transit_checks();
        assert!(checks.iter().any(|c| c.to == to && c.fuel == cost));

        for back in [to, SectorId::HOME] {
            let before = fuel(&engine);
            assert_eq!(go(&mut engine, back), Some("Under way"), "{kind:?}");
            assert_eq!(engine.grids().sector_of(SHIP), back);
            // The drive's, and two ticks' own burn, if they burnt any.
            let burnt = before - fuel(&engine);
            assert!((cost..=cost + 2).contains(&burnt), "{burnt}, not {cost}");
            assert!(!grids_at(&engine, to).is_empty(), "{kind:?}");
            get_clear(&mut engine);
        }
        // There again, it is as it was left.
        let ids = |e: &GameEngine| grids_at(e, to).iter().map(|g| g.id).collect::<Vec<_>>();
        let first = ids(&engine);
        assert_eq!(go(&mut engine, to), Some("Under way"));
        assert_eq!(ids(&engine), first);
    }
}

#[test]
fn a_site_must_be_known_by_kind_and_going_there_tells_the_rest() {
    let mut engine = flown(11);
    let to = of_kind(&engine, SiteKind::Derelict);
    for (intel, answer) in [
        (IntelLevel::Unknown, NOT_SCANNED),
        (IntelLevel::Blip, NOT_SCANNED),
        (IntelLevel::RoughType, "Under way"),
    ] {
        engine.sector_map_mut().get_mut(to).unwrap().intel = intel;
        let offered = engine.transit_checks().iter().any(|c| c.to == to);
        assert_eq!(offered, intel == IntelLevel::RoughType);
        assert_eq!(go(&mut engine, to), Some(answer));
    }
    let site = engine.sector_map().get(to).unwrap();
    assert_eq!(site.intel, IntelLevel::Resolved);
    assert_eq!((site.scan_progress, site.visited), (SCANNED, true));
}

#[test]
fn what_is_found_does_not_depend_on_when() {
    let arrive = |wait: u32| {
        let mut engine = flown(5);
        for _ in 0..wait {
            engine.tick();
        }
        let to = of_kind(&engine, SiteKind::Derelict);
        engine.sector_map_mut().get_mut(to).unwrap().resolve();
        assert_eq!(go(&mut engine, to), Some("Under way"));
        let grid = grids_at(&engine, to)[0];
        let units = units_on(&engine.ecs, grid.id);
        let held: Vec<usize> = units
            .iter()
            .map(|&at| {
                let unit = crate::game::storage::unit_at(&engine.ecs, at).unwrap();
                let held = engine.ecs.get::<Contents>(unit);
                held.map_or(0, |c| c.0.len())
            })
            .collect();
        (grid.transform, held)
    };
    assert_eq!(arrive(0), arrive(40));
}

#[test]
fn derelicts_differ_in_plan_loot_and_whether_someone_waits() {
    let (mut sizes, mut armed) = (std::collections::BTreeSet::new(), 0);
    for seed in 0..40 {
        let mut engine = GameEngine::new_with_test_room();
        let to = of_kind(&engine, SiteKind::Derelict);
        engine.sector_map_mut().get_mut(to).unwrap().seed = seed;
        crate::game::schedule::with_grids(&mut engine.ecs, |world, grids| make(world, grids, to));
        let grid = engine.grids().in_sector(to).next().unwrap();
        sizes.insert(grid.level(0).unwrap().tile_map.width());
        let people = crate::game::people::people(&engine.ecs);
        armed += people
            .filter(|p| p.get::<Position>().is_some_and(|at| at.grid == grid.id))
            .count();
        let stacks: usize = read::with::<Contents>(&engine.ecs)
            .filter(|(e, _)| e.get::<Position>().is_some_and(|at| at.grid == grid.id))
            .map(|(_, c)| c.0.len())
            .sum();
        assert!((5..=13).contains(&stacks), "seed {seed}: {stacks}");
    }
    assert_eq!(sizes.len(), WRECKS.len());
    assert!((10..=30).contains(&armed), "about half: {armed} of 40");
}

#[test]
fn the_map_and_the_places_come_back_from_a_save() {
    let mut engine = flown(23);
    let to = of_kind(&engine, SiteKind::Derelict);
    engine.sector_map_mut().get_mut(to).unwrap().resolve();
    assert_eq!(go(&mut engine, to), Some("Under way"));
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).expect("loads");
    assert_eq!(loaded.sector_map(), engine.sector_map());
    for _ in 0..30 {
        assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
        loaded.tick();
        engine.tick();
    }
    // The map is part of the hash, and a broken one is refused.
    let before = engine.canonical_hash();
    engine.sector_map_mut().sites[3].scan_progress += 1;
    assert_ne!(engine.canonical_hash(), before);
    let mut state = engine.sim_state();
    state.system_map.sites.truncate(1);
    assert!(GameEngine::from_sim_state(&state).is_err());
}

/// Outposts are held, stocked and lit, and cleared once nobody is standing
/// there but the player's.
#[test]
fn an_outpost_has_raiders_and_loot_until_it_is_cleared() {
    let mut engine = flown(11);
    let to = of_kind(&engine, SiteKind::HostileOutpost);
    engine.sector_map_mut().get_mut(to).unwrap().resolve();
    go(&mut engine, to);
    let grid = grids_at(&engine, to)[0];
    let (id, owner) = (grid.id, grid.owner);
    assert_eq!(owner, RAIDER_FACTION);
    let guards: Vec<_> = crate::game::people::people(&engine.ecs)
        .filter(|e| e.get::<Position>().unwrap().grid == id)
        .map(|e| e.id())
        .collect();
    assert!((3..=6).contains(&guards.len()));
    let stocked = units_on(&engine.ecs, id)
        .into_iter()
        .filter_map(|at| crate::game::storage::unit_at(&engine.ecs, at))
        .filter(|&unit| engine.ecs.get::<Contents>(unit).is_some())
        .count();
    assert!(stocked >= 2);
    for _ in 0..20 {
        engine.tick();
    }
    let level = engine.grids().get(id).unwrap().level(0).unwrap();
    assert!(!level.light.light(9, 5).is_dark(), "it has power");
    assert!(!engine.sector_map().get(to).unwrap().cleared);
    for who in guards {
        let mut body = engine.ecs.get_mut::<crate::game::medical::Body>(who);
        body.as_mut().unwrap().knocked_ticks = 100;
    }
    engine.tick();
    assert!(engine.sector_map().get(to).unwrap().cleared);
    assert_eq!(engine.grids().get(id).unwrap().owner, GridOwner::Neutral);
}

/// However long the player takes, whoever waits at a place can breathe.
#[test]
fn whoever_waits_at_a_place_keeps_their_air() {
    let mut engine = GameEngine::new_with_test_room();
    // A hundred times the breath, so air that goes bad does in a short test.
    let mut defs = engine.ecs.resource_mut::<Defs>();
    defs.medical.breathing.exhale_amount *= 100;
    let to = [SiteKind::DistressBeacon, SiteKind::HostileOutpost].map(|k| of_kind(&engine, k));
    crate::game::schedule::with_grids(&mut engine.ecs, |world, grids| {
        to.into_iter().for_each(|to| make(world, grids, to));
    });
    let waiting: Vec<_> = crate::game::people::people(&engine.ecs)
        .filter(|e| {
            let at = e.get::<Position>().unwrap();
            to.contains(&engine.grids().sector_of(at.grid))
        })
        .map(|e| e.id())
        .collect();
    assert!(waiting.len() >= 4);
    for _ in 0..600 {
        engine.tick();
    }
    for who in waiting {
        let body = engine.ecs.get::<crate::game::medical::Body>(who).unwrap();
        assert_eq!(body.oxy, 0, "{}", engine.full_name(who));
    }
}

/// What a wreck was for shows in what is left aboard.
#[test]
fn wrecks_hold_their_own_cargo_and_a_farm_ships_crops_are_ripe() {
    for (n, hulk) in WRECKS.iter().enumerate() {
        let mut engine = GameEngine::new_with_test_room();
        let to = of_kind(&engine, SiteKind::Derelict);
        let site = engine.sector_map().get(to).unwrap().clone();
        let seed = (0..).find(|&s| SimRng::new(s).range(0, WRECKS.len() as u32 - 1) == n as u32);
        engine.sector_map_mut().get_mut(site.id).unwrap().seed = seed.unwrap();
        crate::game::schedule::with_grids(&mut engine.ecs, |world, grids| make(world, grids, to));
        let id = engine.grids().in_sector(to).next().unwrap().id;
        for &(item, count) in hulk.cargo {
            let held: u16 = units_on(&engine.ecs, id)
                .iter()
                .filter_map(|&at| crate::game::storage::unit_at(&engine.ecs, at))
                .filter_map(|unit| engine.ecs.get::<Contents>(unit))
                .flat_map(|c| &c.0)
                .filter_map(|&e| engine.ecs.get::<crate::game::world::Item>(e))
                .filter(|i| i.item_type_id == item)
                .map(|i| i.stack_count)
                .sum();
            assert!(held >= count, "wreck {n}: {held} of item {item}");
        }
        // They keep for the five minutes it takes to get there and look.
        for _ in 0..3000 * u32::from(!hulk.crops.is_empty()) {
            engine.tick();
        }
        let level = engine.grids().get(id).unwrap().level(0).unwrap();
        let trays = hulk.plan.tiles().filter(|t| t.2 == 'p').count();
        assert_eq!(level.trays.len(), trays);
        for tray in level.trays.values() {
            let plant = tray.plant.as_ref().unwrap();
            let def = engine.defs().crops.clone();
            let crop = def.crop(plant.crop).unwrap();
            assert!(
                plant.health > 0 && plant.permille(crop) >= 1000,
                "{plant:?}"
            );
        }
    }
}
