//! Tests of the map's window, from views made up here.

use super::*;
use crate::game::grid::GridId;
use crate::game::sector::{Body, BodyKind};
use crate::game::sensors::Hearing;
use crate::game::view::{MapPing, MapSensor, MapShip};
use crate::game::world::{Position, TileKind};

const WIN: (u32, u32) = (1280, 720);
const HOME: SectorId = SectorId::HOME;
const FIELD: SectorId = SectorId(1);
const BLIP: SectorId = SectorId(2);
const ROUGH: SectorId = SectorId(3);
const ORBIT: SectorId = SectorId(4);
const FAR: SectorId = SectorId(5);
const PLANET: BodyId = BodyId::HOME_PLANET;
const MOON: BodyId = BodyId::HOME_MOON;

/// A sun, a planet with two moons, and a belt.
fn bodies() -> Vec<Body> {
    let body = |name: &str, kind, parent, coords, orbit, size| Body {
        name: name.to_string(),
        kind,
        parent,
        coords,
        orbit,
        size,
        look: 700,
    };
    let sun = Some(BodyId::SUN);
    vec![
        body("Helia", BodyKind::Sun, None, (-6000, 0), 0, 400),
        body("Karst", BodyKind::Planet, sun, (300, 0), 6300, 60),
        body("Orrin", BodyKind::Moon, Some(PLANET), (-20, 15), 320, 9),
        body("Sable", BodyKind::Moon, Some(PLANET), (300, 480), 480, 8),
        body("Inner Belt", BodyKind::Belt, sun, (-6000, 0), 9000, 0),
    ]
}

fn site(id: SectorId, coords: (i32, i32), known: MapKnown) -> MapSite {
    MapSite {
        id,
        coords,
        by: MOON,
        distance: (coords.0.abs() + coords.1.abs()) as u32,
        fuel: None,
        takes: None,
        drive: None,
        scanned: 40,
        hearing: Hearing::WorkedOn,
        visited: false,
        cleared: false,
        known,
    }
}

fn resolved(kind: SiteKind, name: &str, richness: u16) -> MapKnown {
    MapKnown::Resolved {
        kind,
        name: name.to_string(),
        tons: 1600,
        richness: Some(richness),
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
        by: MOON,
        fuel: 2000,
        trip: None,
    };
    let field = MapSite {
        fuel: Some(1500),
        takes: Some(750),
        ..site(
            FIELD,
            (40, 0),
            resolved(SiteKind::AsteroidField, "Ashfall", 4),
        )
    };
    SystemMapView {
        bodies: bodies(),
        sites: vec![
            site(HOME, (0, 0), resolved(SiteKind::Home, "Home", 0)),
            field,
            site(BLIP, (-20, -30), MapKnown::Blip),
            site(ROUGH, (0, -60), MapKnown::Rough(SiteKind::HostileOutpost)),
            MapSite {
                by: PLANET,
                fuel: Some(3000),
                ..site(ORBIT, (368, 0), resolved(SiteKind::Orbit, "Karst orbit", 0))
            },
            MapSite {
                by: BodyId(3),
                ..site(FAR, (300, 520), resolved(SiteKind::Derelict, "Halcyon", 0))
            },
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
            from: (0, 0),
            def: Defs::builtin().sensors.ping().unwrap(),
        },
    }
}

/// The camera on the station's moon.
fn near(view: &SystemMapView) -> MapCamera {
    MapCamera::on(view, map_plot(WIN), MOON)
}

fn drawn(view: &SystemMapView, chosen: SectorId) -> Vec<UiElement> {
    looked_at(view, near(view), MapPick::Site(chosen))
}

fn looked_at(view: &SystemMapView, camera: MapCamera, chosen: MapPick) -> Vec<UiElement> {
    let icons = MapIcons::of(Defs::builtin());
    system_map_elements(view, &icons, WIN, (&camera, chosen, None), None)
}

fn hit_near(view: &SystemMapView, chosen: SectorId, at: (i32, i32)) -> MapHit {
    system_map_hit(view, WIN, (&near(view), MapPick::Site(chosen), None), at)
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
    assert!(has(&blip, "Unknown contact") && has(&blip, "Your crew work out what it is"));
    assert!(!has(&blip, "fuel"));
    let rough = says(&view, ROUGH);
    assert!(has(&rough, "Unidentified hostile outpost"));
    assert!(has(&rough, "Armed enemies"));
    let field = says(&view, FIELD);
    assert!(has(&field, "Ashfall") && has(&field, "Ore: fair") && has(&field, "Size: small"));
    assert!(has(&field, "Trip: 1500 fuel (it has 2000)"));
    assert!(has(&field, "Distance from Shuttle: 40"));
    assert!(!has(&field, "sensor"), "nothing left to work out");
    let mut view = view;
    view.sites[1].known = MapKnown::Resolved {
        kind: SiteKind::AsteroidField,
        name: "Ashfall".to_string(),
        tons: 50_000,
        richness: None,
    };
    let field = says(&view, FIELD);
    assert!(has(&field, "Size: medium, about 50000 t") && !has(&field, "Ore:"));
    assert!(has(&field, "once you are there"));
    for (hearing, words) in [
        (Hearing::Heard, "sensor console could tell"),
        (Hearing::Nothing, "a narrow ping"),
    ] {
        view.sites[2].hearing = hearing;
        assert!(has(&says(&view, BLIP), words));
    }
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
    let plot = map_plot(WIN);
    let pixel = |at| near(&view).pixel(plot, at);
    let hit = |at| hit_near(&view, FIELD, at);
    assert_eq!(hit(pixel((0, 0))), MapHit::Pick(MapPick::Site(HOME)));
    assert_eq!(hit(pixel((40, 0))), MapHit::Pick(MapPick::Site(FIELD)));
    assert_eq!(hit(pixel((-20, 15))), MapHit::Pick(MapPick::Body(MOON)));
    assert_eq!(hit(pixel((20, 0))), MapHit::Plot);
    assert_eq!(hit((1, 1)), MapHit::Outside);
}

/// Far out a moon's sites are a number by it, and it and they by the planet
/// farther still; a click there is on the body.
#[test]
fn crowded_places_are_folded_until_there_is_room() {
    let view = view();
    let plot = map_plot(WIN);
    let at = |cam: &MapCamera, pick| {
        let marks = scene::marks(&view, plot, cam);
        marks.iter().find(|m| m.pick == pick).map(|m| m.folded)
    };
    let (planet, moon) = (MapPick::Body(PLANET), MapPick::Body(MOON));
    let close = near(&view);
    assert_eq!(
        (at(&close, moon), at(&close, MapPick::Site(FIELD))),
        (Some(0), Some(0))
    );
    let middle = MapCamera::on(&view, plot, PLANET);
    // The field, the blip and the outpost; home is never only a number.
    assert_eq!(at(&middle, moon), Some(3));
    assert_eq!(at(&middle, MapPick::Body(BodyId(3))), Some(1));
    assert_eq!(at(&middle, planet), Some(0));
    assert_eq!(at(&middle, MapPick::Site(FIELD)), None);
    let whole = MapCamera::whole(&view, plot);
    assert_eq!((at(&whole, moon), at(&whole, planet)), (None, Some(4)));
    // What is chosen is marked where it is folded.
    let marks = scene::marks(&view, plot, &whole);
    let on = scene::mark_of(&view, &whole, &marks, MapPick::Site(FIELD));
    assert_eq!(on.unwrap().pick, planet);
}

#[test]
fn the_way_in_leads_back_out() {
    let view = view();
    let plot = map_plot(WIN);
    let path = |cam: &MapCamera| cam.path(&view, plot);
    assert_eq!(path(&near(&view)), [BodyId::SUN, PLANET, MOON]);
    assert_eq!(
        path(&MapCamera::on(&view, plot, PLANET)),
        [BodyId::SUN, PLANET]
    );
    assert_eq!(path(&MapCamera::whole(&view, plot)), [BodyId::SUN]);
    let at = button(&view, FIELD, "Helia system");
    assert_eq!(hit_near(&view, FIELD, at), MapHit::Go(BodyId::SUN));
    let at = button(&view, FIELD, "Karst");
    assert_eq!(hit_near(&view, FIELD, at), MapHit::Go(PLANET));
}

#[test]
fn zooming_out_ends_at_the_whole_system_and_in_at_a_few_sites() {
    let view = view();
    let plot = map_plot(WIN);
    let about = plot.centre();
    let whole = MapCamera::whole(&view, plot);
    let out = near(&view).zoomed(&view, plot, -100, about);
    assert!((out.scale() / whole.scale() - 1.0).abs() < 1e-9);
    let close = whole.zoomed(&view, plot, 100, about);
    assert!((5.0..20.0).contains(&close.scale()));
    // Half way there what stays put at both ends has not moved.
    let to = near(&view).zoomed(&view, plot, 3, (400, 300));
    let half = near(&view).toward(to, 0.5);
    let under = near(&view).pixel(plot, (40, 0));
    assert_ne!(under, half.pixel(plot, (40, 0)));
    assert!(half.scale() > near(&view).scale() && half.scale() < to.scale());
}

#[test]
fn a_ship_can_be_sent_into_orbit_but_not_to_land() {
    let mut view = view();
    let camera = near(&view);
    let says = |view: &SystemMapView| -> Vec<String> {
        let all = looked_at(view, camera, MapPick::Body(PLANET));
        let text = all.iter().filter_map(|e| e.text().map(str::to_string));
        text.collect()
    };
    let lines = says(&view);
    assert!(has(&lines, "A planet of rock") && has(&lines, "Moons: 2"));
    assert!(has(&lines, "Known round it: 4") && has(&lines, "No place to land"));
    view.at_helm = true;
    view.sites[4].drive = Some(Ok(()));
    let at = side::drive_button(Parts::of(WIN).side).centre();
    let hit = system_map_hit(&view, WIN, (&camera, MapPick::Body(PLANET), None), at);
    assert_eq!(hit, MapHit::Engage(ORBIT));
    // The sun has none.
    let hit = system_map_hit(&view, WIN, (&camera, MapPick::Body(BodyId::SUN), None), at);
    assert_eq!(hit, MapHit::Panel);
}

#[test]
fn a_ping_waits_for_a_radar_that_can() {
    let mut view = view();
    let at = button(&view, FIELD, "Aim a ping");
    let lines = says(&view, FIELD);
    assert!(has(&lines, "Cooling down: 10 s"));
    assert!(has(
        &lines,
        "Burst of 80 power. Enemies in its cone hear it."
    ));
    assert_eq!(hit_near(&view, FIELD, at), MapHit::Panel);
    (view.ping.check, view.ping.wait) = (Ok(Position::primary(3, 3)), 0);
    assert_eq!(hit_near(&view, FIELD, at), MapHit::Aim);
}

#[test]
fn an_aimed_ping_follows_the_mouse_and_says_what_it_would_do() {
    let mut view = view();
    (view.ping.check, view.ping.wait) = (Ok(Position::primary(3, 3)), 0);
    let (plot, camera) = (map_plot(WIN), near(&view));
    let aim = first_aim(&view);
    let at = camera.pixel(plot, (40, 0));
    let aim = aim_at(&view, plot, &camera, aim, at);
    assert_eq!(aim.angle, 16384, "to the right");
    assert_eq!(
        aim_at(&view, plot, &camera, aim, camera.pixel(plot, (0, 0))),
        aim
    );
    // Anywhere on the plot a click sends it, on a mark too.
    let looks = (&camera, MapPick::Site(FIELD), Some(aim));
    assert_eq!(system_map_hit(&view, WIN, looks, at), MapHit::Ping);

    let (narrow, wide) = (wider(&view, aim, -50), wider(&view, aim, 50));
    assert_eq!((narrow.width, wide.width), (8, 120));
    assert_eq!(wider(&view, wide, -50), narrow);
    let words = |aim| aim::says(&view, aim).to_string();
    assert!(words(narrow).contains("name and size"), "{}", words(narrow));
    assert!(words(wide).contains("only finds"), "{}", words(wide));
    assert!(!words(wide).contains("enemy"));
    let up = PingAim { angle: 0, ..narrow };
    assert!(words(up).contains("A known enemy would hear it"));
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
    assert_eq!(hit_near(&view, FIELD, at), MapHit::Panel);
    view.sites[1].drive = Some(Ok(()));
    let hit = hit_near(&view, FIELD, at);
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
fn choices_go_round_what_is_seen_and_begin_with_the_nearest_known() {
    let view = view();
    let site = MapPick::Site;
    assert_eq!(first_choice(&view), site(FIELD), "a blip is not to fly to");
    let next = |from, forward| next_choice(&view, WIN, (&near(&view), from), forward);
    assert_eq!(next(site(HOME), true), site(FIELD));
    assert_eq!(next(site(ROUGH), true), MapPick::Body(MOON));
    assert_eq!(next(MapPick::Body(MOON), false), site(ROUGH));
}

/// Under way at the helm, the button turns the ship round whatever is
/// chosen, and the ship is between the two places.
#[test]
fn a_ship_under_way_shows_on_its_way_and_can_turn_round() {
    let mut view = view();
    let ship = view.from.as_mut().unwrap();
    ship.trip = Some(crate::game::sector::trip::Trip {
        ship: GridId(1),
        sector: SectorId(60_000),
        from: HOME,
        to: FIELD,
        gone: 150,
        long: 300,
        back: false,
    });
    ship.sector = SectorId(60_000);
    ship.coords = (20, 0);
    view.ships = vec![ship.clone()];
    view.at_helm = true;
    for site in &mut view.sites {
        site.drive = Some(if site.id == HOME { Ok(()) } else { Err("no") });
    }
    assert_eq!(first_choice(&view), MapPick::Site(FIELD));
    for pick in [FIELD, BLIP, HOME] {
        let there = target(&view, MapPick::Site(pick)).unwrap();
        assert_eq!(there.id, HOME, "back to where it came from");
    }
    let said = says(&view, FIELD);
    assert!(
        said.iter().any(|t| t == "Shuttle arrives in 0:15"),
        "{said:?}"
    );
    assert!(said.iter().any(|t| t == "Turn round"), "{said:?}");
}
