use super::*;
use crate::game::demo_scene::STATION_TELESCOPE;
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
    let id = SectorId(2);
    let mut map = engine.sector_map_mut();
    let site = map.get_mut(id).unwrap();
    (site.intel, site.scan_progress) = (intel, 600);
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
    assert_eq!(blip.scanned, 60);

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
        richness: real.richness,
    };
    let site = view.site(id).unwrap();
    assert_eq!((&site.known, site.scanning), (&all, false));
}

#[test]
fn distances_and_fuel_are_from_the_ship() {
    let mut engine = demo();
    let belt = |e: &GameEngine| e.system_map_view(false).site(BELT).cloned().unwrap();
    // 24 and 18 units off: 30, at 300 fuel and 30 a unit.
    assert_eq!(
        (belt(&engine).distance, belt(&engine).fuel),
        (30, Some(1200))
    );
    engine.grids_mut().get_mut(SHIP).unwrap().sector = BELT;
    assert_eq!((belt(&engine).distance, belt(&engine).fuel), (0, None));
    let view = engine.system_map_view(false);
    let home = view.site(SectorId::HOME).unwrap();
    assert_eq!((home.distance, home.fuel), (30, Some(1200)));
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
    assert_eq!(counts(&engine), [(1, 1), (0, 0), (0, 0), (1, 1)]);
    let map = &mut engine.base_level_mut().tile_map;
    let (x, y) = STATION_TELESCOPE;
    map.set_tile(x + 1, y, TileKind::Telescope).unwrap();
    let on = &mut engine.base_level_mut().power.powered;
    on.retain(|&at| at != (x, y));
    assert_eq!(counts(&engine)[0], (2, 0));
}

#[test]
fn a_site_being_scanned_says_so() {
    let mut engine = demo();
    let id = known(&mut engine, IntelLevel::Blip);
    let scanning = |e: &GameEngine| e.system_map_view(false).site(id).unwrap().scanning;
    assert!(scanning(&engine));
    engine.base_level_mut().power.powered.clear();
    assert!(!scanning(&engine));
}

#[test]
fn a_ping_needs_a_radar_with_power_that_has_cooled_down() {
    let mut engine = demo();
    let ping = |e: &GameEngine| e.system_map_view(false).ping;
    assert_eq!(ping(&engine).check, Err("No active radar"));
    // In place of the telescope, which is wired.
    let (x, y) = STATION_TELESCOPE;
    let map = &mut engine.base_level_mut().tile_map;
    let facing = map.heading(x, y);
    map.set_tile(x, y, TileKind::ActiveRadar).unwrap();
    map.set_heading(x, y, facing).unwrap();
    engine.base_level_mut().power.powered.clear();
    assert_eq!(ping(&engine).check, Err(NO_POWER));
    engine.tick();
    assert!(ping(&engine).check.is_err(), "the station is 5 short");
    for net in &mut engine.base_level_mut().power.networks {
        net.supply += 100;
    }
    let radar = Position::primary(x, y);
    assert_eq!(ping(&engine).check, Ok(radar));
    let cooling = Radar {
        wait: 95,
        pinging: false,
    };
    let radars = &mut engine.base_level_mut().radars;
    radars.insert((x, y), cooling);
    let after = ping(&engine);
    assert_eq!((after.check, after.wait), (Err("Cooling down"), 95));
    let burst = engine.defs().sensors.ping().unwrap().power_spike;
    assert_eq!(after.power, burst);
}
