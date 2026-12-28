use super::*;
use crate::game::demo_scene::{SHUTTLE_SENSORS, STATION_SENSORS};
use crate::game::heading::Heading;
use crate::game::sensors::{Radar, NO_POWER};
use crate::game::GridTransform;

const BELT: SectorId = SectorId::ASTEROID_BELT;
const SHIP: GridId = GridId(1);

fn demo() -> GameEngine {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    engine
}

/// The first site of the demo's map past the field everyone knows, with
/// `intel` on it.
fn known(engine: &mut GameEngine, intel: IntelLevel) -> SectorId {
    let mut map = engine.sector_map_mut();
    let unknown = |s: &&crate::game::sector::SectorSite| s.kind == SiteKind::Derelict;
    let id = map.sites.iter().find(unknown).unwrap().id;
    let site = map.get_mut(id).unwrap();
    (site.intel, site.scan_progress) = (intel, 300);
    id
}

#[test]
fn a_site_shows_no_more_than_is_known_of_it() {
    let mut engine = demo();
    let id = known(&mut engine, IntelLevel::Unknown);
    assert_eq!(engine.system_map_view(false).site(id), None);

    known(&mut engine, IntelLevel::Blip);
    let blip = engine.system_map_view(false).site(id).cloned().unwrap();
    assert_eq!((blip.known, blip.fuel), (MapKnown::Blip, None));
    assert_eq!(blip.scanned, 100 * 100 / 350);

    known(&mut engine, IntelLevel::RoughType);
    let real = engine.sector_map().get(id).cloned().unwrap();
    let view = engine.system_map_view(false);
    let rough = view.site(id).unwrap();
    assert_eq!(rough.known, MapKnown::Rough(real.kind));

    engine.sector_map_mut().get_mut(id).unwrap().resolve();
    let view = engine.system_map_view(false);
    let all = MapKnown::Resolved {
        kind: real.kind,
        name: real.name,
        tons: real.tons,
        richness: None,
    };
    let site = view.site(id).unwrap();
    assert_eq!(site.known, all, "what is in it shows only there");
}

#[test]
fn distances_and_fuel_are_from_the_ship() {
    let mut engine = demo();
    let belt = |e: &GameEngine| e.system_map_view(false).site(BELT).cloned().unwrap();
    // 24 and 18 units off: 30: half a minute, at 300 fuel and 3 a tick.
    assert_eq!(
        (belt(&engine).distance, belt(&engine).fuel),
        (30, Some(1203))
    );
    engine.grids_mut().get_mut(SHIP).unwrap().sector = BELT;
    assert_eq!((belt(&engine).distance, belt(&engine).fuel), (0, None));
    let view = engine.system_map_view(false);
    let home = view.site(SectorId::HOME).unwrap();
    assert_eq!((home.distance, home.fuel), (30, Some(1203)));
    assert_eq!(view.ships.len(), 1);
    assert_eq!(view.ships[0].coords, (24, -18));
}

#[test]
fn only_the_map_of_a_helm_sends_a_ship_anywhere() {
    use crate::game::demo_scene::SHUTTLE_HELM as HELM;
    use crate::game::world::Piloting;
    let mut engine = demo();
    let drive = |e: &GameEngine, helm| e.system_map_view(helm).site(BELT).unwrap().drive;
    assert_eq!(drive(&engine, true), None, "nobody is at a helm");
    let player = engine.player().unwrap();
    let helm = Piloting::new(SHIP, 0, HELM);
    engine.ecs.entity_mut(player).insert(helm);
    assert_eq!(drive(&engine, false), None);
    assert_eq!(drive(&engine, true), Some(Err("Undock first")));
    let fuel = |e: &GameEngine| e.system_map_view(true).from.unwrap().fuel;
    let docked = fuel(&engine);
    crate::game::dock::undock(engine.grids_mut(), SHIP, |_| false).unwrap();
    let ship = engine.grids_mut().get_mut(SHIP).unwrap();
    ship.transform = GridTransform::at_tile(900, 900, 0);
    assert_eq!(fuel(&engine), docked, "never the station's");
    let view = engine.system_map_view(true);
    assert_eq!(view.site(BELT).unwrap().drive, Some(Ok(())));
    assert_eq!(
        view.site(SectorId::HOME).unwrap().drive,
        None,
        "it is there"
    );
    assert_eq!(view.from.map(|s| s.grid), Some(SHIP));
    let id = known(&mut engine, IntelLevel::Blip);
    let blip = engine.system_map_view(true).site(id).unwrap().drive;
    assert!(matches!(blip, Some(Err(_))), "nobody knows what is there");
}

#[test]
fn sensors_are_counted_with_and_without_power() {
    let mut engine = demo();
    let counts = |e: &GameEngine| {
        let view = e.system_map_view(false);
        let all = view.sensors.iter().chain([&view.consoles]);
        all.map(|s| (s.built, s.powered)).collect::<Vec<_>>()
    };
    assert_eq!(counts(&engine), [(2, 2), (2, 2), (2, 2), (3, 3)]);
    let map = &mut engine.base_level_mut().tile_map;
    let (x, y) = STATION_SENSORS[0].1;
    map.set_tile(x + 1, y, TileKind::Telescope).unwrap();
    let on = &mut engine.base_level_mut().power.powered;
    on.retain(|&at| at != (x, y));
    assert_eq!(counts(&engine)[0], (3, 1));
}

#[test]
fn a_site_that_is_heard_says_so() {
    let mut engine = demo();
    let id = known(&mut engine, IntelLevel::Blip);
    let heard = |e: &GameEngine| e.system_map_view(false).site(id).unwrap().hearing;
    let mut map = engine.sector_map_mut();
    map.get_mut(id).unwrap().signature.thermal = 600;
    assert_eq!(heard(&engine), Hearing::Heard);
    for grid in engine.grids_mut().iter_mut() {
        grid.level_mut(0).unwrap().power.powered.clear();
    }
    assert_eq!(heard(&engine), Hearing::Nothing);
}

#[test]
fn a_ping_needs_a_radar_with_power_that_has_cooled_down() {
    let mut engine = demo();
    let ping = |e: &GameEngine| e.system_map_view(false).ping;
    for (grid, sensors) in [(SHIP, SHUTTLE_SENSORS), (GridId::PRIMARY, STATION_SENSORS)] {
        let (x, y) = sensors[2].1;
        let grid = engine.grids_mut().get_mut(grid).unwrap();
        let map = &mut grid.level_mut(0).unwrap().tile_map;
        map.set_tile(x, y, TileKind::Space).unwrap();
    }
    assert_eq!(ping(&engine).check, Err("No active radar"));
    let (x, y) = STATION_SENSORS[2].1;
    let map = &mut engine.base_level_mut().tile_map;
    map.set_tile(x, y, TileKind::ActiveRadar).unwrap();
    map.set_heading(x, y, Heading::S).unwrap();
    engine.base_level_mut().power.powered.clear();
    assert_eq!(ping(&engine).check, Err(NO_POWER));
    engine.tick();
    for net in &mut engine.base_level_mut().power.networks {
        (net.supply, net.stored, net.ready) = (net.demand + 79, 0, 0);
    }
    assert!(ping(&engine).check.is_err(), "one short");
    for net in &mut engine.base_level_mut().power.networks {
        net.supply += 1;
    }
    let radar = Position::primary(x, y);
    assert_eq!(ping(&engine).check, Ok(radar));
    let cooling = Radar {
        wait: 95,
        pinging: None,
    };
    let radars = &mut engine.base_level_mut().radars;
    radars.insert((x, y), cooling);
    let after = ping(&engine);
    assert_eq!((after.check, after.wait), (Err("Cooling down"), 95));
    let burst = engine.defs().sensors.ping().unwrap().power_spike;
    assert_eq!(after.def.power_spike, burst);
}
