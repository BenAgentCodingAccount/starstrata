//! What is known of the site or the body chosen, and, with the map opened at a helm,
//! the button that engages the ship's drive for it.

use super::{kind, name};
use crate::game::sector::trip::how_long;
use crate::game::sector::{size_in_words, BodyId, BodyKind, SiteKind};
use crate::game::sensors::Hearing;
use crate::game::view::{MapKnown, MapSite, SystemMapView};
use crate::render::ui::widgets::{bar, boxed, button, label, Ink, Look, Rich};
use crate::render::ui::{theme, Align, Rect, UiElement};

const LINE: i32 = 26;
/// How rich a field is with this many veins to an asteroid, at least.
const RICH: u16 = 5;
const FAIR: u16 = 3;

/// The drive's button, in the box `side`.
pub fn drive_button(side: Rect) -> Rect {
    let y = side.bottom() - theme::PAD - 2 * LINE - theme::BUTTON_H;
    let w = side.w as i32 - 2 * theme::PAD;
    Rect::new(side.x + theme::PAD, y, w, theme::BUTTON_H)
}

/// The button that shows a body and what is round it, over the drive's.
pub fn closer_button(side: Rect) -> Rect {
    let r = drive_button(side);
    Rect {
        y: r.y - theme::GAP - theme::BUTTON_H,
        ..r
    }
}

/// What there is to say of a planet, a moon or the sun, and the drive for
/// an orbit round it.
pub fn body_elements(
    view: &SystemMapView,
    id: BodyId,
    side: Rect,
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let mut out = vec![boxed(side, theme::WELL, theme::EDGE)];
    let Some(body) = view.body(id) else {
        return out;
    };
    let mut y = side.y + 8;
    let mut line = |size, color, says: Rich, high: i32| {
        let r = Rect::new(side.x + theme::PAD, y, side.w as i32 - 2 * theme::PAD, LINE);
        out.push(label(r, Align::Left, size, color, says));
        y += high;
    };
    line(
        theme::TITLE,
        theme::TEXT,
        body.name.as_str().into(),
        LINE + 6,
    );
    let round = body.parent.and_then(|p| view.body(p));
    let what = match body.kind {
        BodyKind::Sun => "The sun".to_string(),
        BodyKind::Planet => "A planet of rock".to_string(),
        BodyKind::Giant => "A planet of gas".to_string(),
        BodyKind::Moon => format!("A moon of {}", round.map_or("a planet", |b| &b.name)),
        BodyKind::Belt => "An asteroid belt".to_string(),
    };
    let dim = theme::TEXT_DIM;
    line(theme::BODY, dim, what.into(), LINE);
    let moons = view.bodies.iter().filter(|b| b.parent == Some(id));
    let moons = moons.filter(|b| b.kind == BodyKind::Moon).count();
    if moons > 0 {
        line(theme::BODY, dim, format!("Moons: {moons}").into(), LINE);
    }
    let by = |s: &&MapSite| {
        let on_a_moon = view.body(s.by).is_some_and(|b| b.parent == Some(id));
        !s.is_orbit() && kind(s) != Some(SiteKind::Home) && (s.by == id || on_a_moon)
    };
    if id != BodyId::SUN {
        let known = view.sites.iter().filter(by).count();
        let says = match known {
            0 => "Nothing known round it".to_string(),
            n => format!("Known round it: {n}"),
        };
        line(theme::BODY, dim, says.into(), LINE);
    }
    let orbit = view.orbit(id);
    if let Some(orbit) = orbit {
        for says in way(view, orbit) {
            line(theme::BODY, dim, says, LINE);
        }
        line(
            theme::SMALL,
            theme::TEXT_OFF,
            "No place to land, but a ship can".into(),
            18,
        );
        line(
            theme::SMALL,
            theme::TEXT_OFF,
            "go into orbit and look around".into(),
            LINE,
        );
    }
    let r = closer_button(side);
    let hovered = cursor.is_some_and(|(x, y)| r.contains(x, y));
    out.extend(button(r, "Look closer", Look::on(false), hovered));
    match orbit {
        Some(orbit) => out.extend(drive(view, orbit, side, cursor)),
        None if view.trip().is_some() => out.extend(turn_back(side, cursor)),
        None => {}
    }
    out
}

/// The keys, at the foot; others while a ping is being `aimed`.
pub fn hint(view: &SystemMapView, aimed: bool, side: Rect) -> UiElement {
    let says = match view.at_helm {
        _ if aimed => "Arrows: turn and widen    Esc: stop",
        true => "Wheel: zoom    Drag: move    Enter: engage",
        false => "Wheel: zoom    Drag: move    Arrows: choose",
    };
    let y = side.bottom() - 6 - LINE;
    let low = Rect::new(side.x + theme::PAD, y, side.w as i32 - 2 * theme::PAD, LINE);
    label(low, Align::Centre, theme::SMALL, theme::TEXT_OFF, says)
}

pub fn elements(
    view: &SystemMapView,
    site: &MapSite,
    side: Rect,
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let mut out = vec![boxed(side, theme::WELL, theme::EDGE)];
    let inner = |y: i32| {
        let w = side.w as i32 - 2 * theme::PAD;
        Rect::new(side.x + theme::PAD, y, w, LINE)
    };
    let mut y = side.y + 8;
    out.push(label(
        inner(y),
        Align::Left,
        theme::TITLE,
        theme::TEXT,
        name(site),
    ));
    y += LINE + 6;
    for line in what(site).into_iter().chain(way(view, site)) {
        out.push(label(
            inner(y),
            Align::Left,
            theme::BODY,
            theme::TEXT_DIM,
            line,
        ));
        y += LINE;
    }
    if site.known == MapKnown::Blip {
        let lines = match site.hearing {
            Hearing::WorkedOn => ["Your crew work out what it is", ""],
            Hearing::Heard => [
                "The sensors hear it. Someone at a",
                "sensor console could tell what it is",
            ],
            Hearing::Nothing => [
                "Too quiet to hear from here:",
                "a narrow ping would tell more",
            ],
        };
        for says in lines.into_iter().filter(|s| !s.is_empty()) {
            let (size, dim) = (theme::SMALL, theme::TEXT_DIM);
            out.push(label(inner(y + 6), Align::Left, size, dim, says));
            y += 20;
        }
        let at = Rect {
            h: 10,
            ..inner(y + 14)
        };
        out.extend(bar(at, (site.scanned.into(), 100), theme::ACCENT_EDGE));
    }
    out.extend(drive(view, site, side, cursor));
    out
}

/// What it is, in a few lines.
fn what(site: &MapSite) -> Vec<Rich> {
    let Some(kind) = kind(site) else {
        return vec!["Something is there".into()];
    };
    let mut out = Vec::new();
    if let MapKnown::Resolved { tons, richness, .. } = site.known {
        let words = kind.words();
        let first = words[..1].to_uppercase() + &words[1..];
        // Home's name says it.
        if kind != SiteKind::Home {
            out.push(Rich::inked(first, Ink::of_site(kind)));
        }
        if !matches!(kind, SiteKind::Home | SiteKind::Orbit) {
            let size = size_in_words(kind, tons);
            out.push(format!("Size: {size}").into());
        }
        if let (SiteKind::AsteroidField, Some(richness)) = (kind, richness) {
            let how = match richness {
                RICH.. => "rich",
                FAIR.. => "fair",
                _ => "poor",
            };
            let ore = Rich::from("Ore: ").ink(Ink::Ore, how);
            out.push(ore.plain(&format!(", veins to an asteroid: {richness}")));
        }
    }
    out.extend(match kind {
        SiteKind::Home => Some("Your station".into()),
        SiteKind::Orbit => Some("Empty space round it".into()),
        SiteKind::AsteroidField | SiteKind::Derelict if !site.visited => {
            Some("What it holds shows once you are there".into())
        }
        SiteKind::AsteroidField => None,
        SiteKind::Derelict => {
            Some(Rich::from("Salvage. ").ink(Ink::Warn, "Someone armed may be aboard."))
        }
        SiteKind::DistressBeacon if site.cleared => Some("You took them in".into()),
        SiteKind::DistressBeacon => Some("They need help, and would join you".into()),
        SiteKind::HostileOutpost if site.cleared => {
            Some("You cleared it: no more raids from there".into())
        }
        SiteKind::HostileOutpost => Some(Rich::inked(
            "Armed enemies, nobody knows how many",
            Ink::Warn,
        )),
    });
    out
}

/// How far it is and what it takes to fly there.
fn way(view: &SystemMapView, site: &MapSite) -> Vec<Rich> {
    let from = view.from.as_ref();
    let mut out = Vec::new();
    let here = view.ships.iter().filter(|s| s.coords == site.coords);
    let here: Vec<&str> = here.map(|s| s.name.as_str()).collect();
    for ship in &view.ships {
        let coming = ship.trip.as_ref().filter(|t| t.bound_for() == site.id);
        if let Some(trip) = coming {
            let left = how_long(trip.left());
            out.push(Rich::from(format!("{} arrives in ", ship.name)).ink(Ink::Fuel, &left));
        }
    }
    if !here.is_empty() {
        out.push(format!("Here now: {}", here.join(", ")).into());
    }
    if site.distance > 0 {
        let whose = from.map_or("home", |s| s.name.as_str());
        out.push(format!("Distance from {whose}: {}", site.distance).into());
    }
    if let Some(fuel) = site.fuel {
        let line = Rich::from("Trip: ").ink(Ink::Fuel, &format!("{fuel} fuel"));
        out.push(match from {
            Some(ship) if ship.fuel < u64::from(fuel) => {
                line.ink(Ink::Warn, &format!(" (it has {})", ship.fuel))
            }
            Some(ship) => line.plain(&format!(" (it has {})", ship.fuel)),
            None => line,
        });
    }
    if let Some(takes) = site.takes {
        let long = how_long(takes);
        out.push(Rich::from("Under way for ").ink(Ink::Fuel, &long));
    }
    if site.visited && site.distance > 0 && kind(site) != Some(SiteKind::Home) {
        out.push("You have been there".into());
    }
    out
}

/// The button that turns a ship under way round, whatever is chosen.
fn turn_back(side: Rect, cursor: Option<(i32, i32)>) -> Vec<UiElement> {
    let r = drive_button(side);
    let hovered = cursor.is_some_and(|(x, y)| r.contains(x, y));
    button(r, "Turn round", Look::On, hovered)
}

/// The drive's button and why it can't engage; away from a helm, where to
/// go to fly.
fn drive(
    view: &SystemMapView,
    site: &MapSite,
    side: Rect,
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    if view.trip().is_some() {
        return turn_back(side, cursor);
    }
    let r = drive_button(side);
    let under = Rect::new(r.x, r.bottom() + 2, r.w as i32, LINE);
    match site.drive {
        Some(check) => {
            let hovered = cursor.is_some_and(|(x, y)| r.contains(x, y));
            let look = if check.is_ok() { Look::On } else { Look::Off };
            let mut out = button(r, "Engage drive", look, hovered);
            if let Err(why) = check {
                let ink = theme::WARN;
                out.push(label(under, Align::Centre, theme::SMALL, ink, why));
            }
            out
        }
        None if site.distance > 0 => {
            let says = "To fly there, take a ship's helm";
            vec![label(
                under,
                Align::Centre,
                theme::SMALL,
                theme::TEXT_DIM,
                says,
            )]
        }
        None => Vec::new(),
    }
}
