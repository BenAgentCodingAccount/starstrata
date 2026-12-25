//! Tests of the map's window, from views made up here.

use super::*;
use crate::game::grid::GridId;
use crate::game::view::{MapPing, MapSensor, MapShip};
use crate::game::world::{Position, TileKind};

const WIN: (u32, u32) = (1280, 720);
const HOME: SectorId = SectorId::HOME;
const FIELD: SectorId = SectorId(1);
const BLIP: SectorId = SectorId(2);
const ROUGH: SectorId = SectorId(3);

fn site(id: SectorId, coords: (i32, i32), known: MapKnown) -> MapSite {
    MapSite {
        id,
        coords,
        distance: (coords.0.abs() + coords.1.abs()) as u32,
        fuel: None,
        drive: None,
        scanned: 40,
        scanning: true,
        visited: false,
        cleared: false,
        known,
    }
}

fn resolved(kind: SiteKind, name: &str, richness: u16) -> MapKnown {
    MapKnown::Resolved {
        kind,
        name: name.to_string(),
        richness,
    }
}

fn sensor(kind: TileKind, name: &str, built: u32, powered: u32) -> MapSensor {
    MapSensor {
        kind,
        name: name.to_string(),
        built,
        powered,
    }
}

fn view() -> SystemMapView {
    let ship = MapShip {
        grid: GridId(1),
        name: "Shuttle".to_string(),
        sector: HOME,
        coords: (0, 0),
        fuel: 2000,
    };
    let field = MapSite {
        fuel: Some(1500),
        ..site(
            FIELD,
            (40, 0),
            resolved(SiteKind::AsteroidField, "Ashfall", 4),
        )
    };
    SystemMapView {
        radius: 100,
        sites: vec![
            site(HOME, (0, 0), resolved(SiteKind::Home, "Home", 0)),
            field,
            site(BLIP, (-20, 30), MapKnown::Blip),
            site(ROUGH, (0, -80), MapKnown::Rough(SiteKind::HostileOutpost)),
        ],
        ships: vec![ship.clone()],
        from: Some(ship),
        at_helm: false,
        sensors: vec![
            sensor(TileKind::Telescope, "Telescope", 1, 1),
            sensor(TileKind::PassiveRadar, "Passive Radar", 0, 0),
            sensor(TileKind::ActiveRadar, "Active Radar", 2, 1),
        ],
        consoles: sensor(TileKind::SensorConsole, "Sensor Console", 1, 0),
        manned: false,
        ping: MapPing {
            check: Err("Cooling down"),
            wait: 95,
            power: 80,
        },
    }
}

fn drawn(view: &SystemMapView, chosen: SectorId) -> Vec<UiElement> {
    let icons = MapIcons::of(Defs::builtin());
    system_map_elements(view, &icons, WIN, chosen, None)
}

fn says(view: &SystemMapView, chosen: SectorId) -> Vec<String> {
    let all = drawn(view, chosen);
    all.iter()
        .filter_map(|e| e.text().map(str::to_string))
        .collect()
}

fn has(lines: &[String], part: &str) -> bool {
    lines.iter().any(|l| l.contains(part))
}

/// The middle of the button that says `text`.
fn button(view: &SystemMapView, chosen: SectorId, text: &str) -> (i32, i32) {
    let all = drawn(view, chosen);
    let found = all.iter().find_map(|e| match e {
        UiElement::Label { rect, text: t, .. } if t == text => Some(rect.centre()),
        _ => None,
    });
    found.unwrap()
}

#[test]
fn each_level_of_intel_is_drawn_as_much_as_it_is_worth() {
    let view = view();
    let blip = says(&view, BLIP);
    assert!(has(&blip, "Unknown contact") && has(&blip, "Scanning: 40%"));
    assert!(!has(&blip, "fuel"));
    let rough = says(&view, ROUGH);
    assert!(has(&rough, "Unidentified hostile outpost"));
    assert!(has(&rough, "Armed enemies"));
    let field = says(&view, FIELD);
    assert!(has(&field, "Ashfall") && has(&field, "Ore: fair"));
    assert!(has(&field, "Trip: 1500 fuel (it has 2000)"));
    assert!(has(&field, "Distance from Shuttle: 40"));
    assert!(!has(&field, "Scan"), "nothing left to scan");
}

/// A blip has no picture that would tell what it is.
#[test]
fn a_blip_has_no_icon() {
    let sprites = |v: &SystemMapView| {
        let all = drawn(v, HOME);
        let icons = all.iter().filter(|e| matches!(e, UiElement::Sprite { .. }));
        icons.count()
    };
    let mut view = view();
    // Home, the field, the outpost and the ship.
    assert_eq!(sprites(&view), 4);
    view.sites.retain(|s| s.id != BLIP);
    assert_eq!(sprites(&view), 4);
}

#[test]
fn what_things_are_is_coloured() {
    let inks = |chosen| {
        let all = drawn(&view(), chosen);
        let marks: Vec<Ink> = all.iter().flat_map(|e| e.inked()).map(|w| w.0).collect();
        marks
    };
    assert!(inks(ROUGH).contains(&Ink::Foe));
    assert!(inks(FIELD).contains(&Ink::Ore) && inks(FIELD).contains(&Ink::Fuel));
    assert!(inks(BLIP).contains(&Ink::Site));
}

#[test]
fn a_mark_is_chosen_where_it_is_drawn() {
    let view = view();
    let (x, y) = Parts::of(WIN).plot.centre();
    let hit = |at| system_map_hit(&view, WIN, FIELD, at);
    assert_eq!(hit((x, y)), MapHit::Site(HOME));
    let across = Parts::of(WIN).plot.w as i32;
    assert_eq!(hit((x + 40 * across / 224, y)), MapHit::Site(FIELD));
    assert_eq!(hit((x + 20 * across / 224, y)), MapHit::Panel);
    assert_eq!(hit((1, 1)), MapHit::Outside);
}

#[test]
fn a_ping_waits_for_a_radar_that_can() {
    let mut view = view();
    let at = button(&view, FIELD, "Active Ping");
    let lines = says(&view, FIELD);
    assert!(has(&lines, "Cooling down: 10 s"));
    assert!(has(&lines, "Burst of 80 power. Enemies in reach hear it."));
    assert_eq!(system_map_hit(&view, WIN, FIELD, at), MapHit::Panel);
    view.ping = MapPing {
        check: Ok(Position::primary(3, 3)),
        wait: 0,
        power: 80,
    };
    assert_eq!(system_map_hit(&view, WIN, FIELD, at), MapHit::Ping);
}

#[test]
fn the_drive_engages_only_when_it_can() {
    let mut view = view();
    assert!(!has(&says(&view, FIELD), "Engage drive"));
    assert!(has(&says(&view, FIELD), "take a ship's helm"));
    view.at_helm = true;
    view.sites[1].drive = Some(Err("Undock first"));
    let at = button(&view, FIELD, "Engage drive");
    assert!(has(&says(&view, FIELD), "Undock first"));
    assert_eq!(system_map_hit(&view, WIN, FIELD, at), MapHit::Panel);
    view.sites[1].drive = Some(Ok(()));
    let hit = system_map_hit(&view, WIN, FIELD, at);
    assert_eq!(hit, MapHit::Engage(FIELD));
}

#[test]
fn the_strip_says_what_has_power() {
    let lines = says(&view(), FIELD);
    for part in ["1 on", "none", "1 of 2 on", "no power"] {
        assert!(lines.iter().any(|l| l == part), "{part}: {lines:?}");
    }
}

#[test]
fn choices_go_round_and_begin_with_the_nearest_known() {
    let view = view();
    assert_eq!(
        first_choice(&view),
        FIELD,
        "the blip is no nearer to fly to"
    );
    assert_eq!(next_choice(&view, ROUGH, true), HOME);
    assert_eq!(next_choice(&view, HOME, false), ROUGH);
}
