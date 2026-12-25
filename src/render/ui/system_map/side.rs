//! What is known of the site chosen, and, with the map opened at a helm,
//! the button that engages the ship's drive for it.

use super::{kind, name};
use crate::game::sector::SiteKind;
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
    if !matches!(site.known, MapKnown::Resolved { .. }) {
        let says = match site.scanning {
            true => format!("Scanning: {}%", site.scanned),
            false => format!("Scanned {}%, no sensor on it now", site.scanned),
        };
        out.push(label(
            inner(y + 6),
            Align::Left,
            theme::BODY,
            theme::TEXT_DIM,
            says,
        ));
        let at = Rect {
            h: 10,
            ..inner(y + 6 + LINE)
        };
        out.extend(bar(at, (site.scanned.into(), 100), theme::ACCENT_EDGE));
    }
    out.extend(drive(site, side, cursor));
    let hint = match view.at_helm {
        true => "Arrows: choose    Enter: engage    Esc: close",
        false => "Arrows: choose    Esc: close",
    };
    let low = inner(side.bottom() - 6 - LINE);
    out.push(label(
        low,
        Align::Centre,
        theme::SMALL,
        theme::TEXT_OFF,
        hint,
    ));
    out
}

/// What it is, in a few lines.
fn what(site: &MapSite) -> Vec<Rich> {
    let Some(kind) = kind(site) else {
        return vec!["Something is there. A sensor will tell what.".into()];
    };
    let mut out = Vec::new();
    if let MapKnown::Resolved { richness, .. } = site.known {
        let words = kind.words();
        let first = words[..1].to_uppercase() + &words[1..];
        // Home's name says it.
        if kind != SiteKind::Home {
            out.push(Rich::inked(first, Ink::of_site(kind)));
        }
        if kind == SiteKind::AsteroidField {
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
        SiteKind::AsteroidField => None,
        SiteKind::Derelict => {
            Some(Rich::from("Salvage. ").ink(Ink::Warn, "Someone armed may be aboard."))
        }
        SiteKind::DistressBeacon if site.cleared => Some("You took them in".into()),
        SiteKind::DistressBeacon => Some("They need help, and would join you".into()),
        SiteKind::HostileOutpost if site.cleared => {
            Some("You cleared it: no more raids from there".into())
        }
        SiteKind::HostileOutpost => Some(Rich::inked("Armed enemies hold it", Ink::Warn)),
    });
    out
}

/// How far it is and what it takes to fly there.
fn way(view: &SystemMapView, site: &MapSite) -> Vec<Rich> {
    let from = view.from.as_ref();
    let mut out = Vec::new();
    let here = view.ships.iter().filter(|s| s.coords == site.coords);
    let here: Vec<&str> = here.map(|s| s.name.as_str()).collect();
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
    if site.visited && site.distance > 0 && kind(site) != Some(SiteKind::Home) {
        out.push("You have been there".into());
    }
    out
}

/// The drive's button and why it can't engage; away from a helm, where to
/// go to fly.
fn drive(site: &MapSite, side: Rect, cursor: Option<(i32, i32)>) -> Vec<UiElement> {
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
