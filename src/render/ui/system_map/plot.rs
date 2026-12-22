//! The plot: home in the middle with a ring every 50 units round it, a mark
//! for each site and ship, their names where they lie clear of one another,
//! and a dotted line from the ship to the site chosen.

use super::{kind, name, MapIcons};
use crate::game::sector::SectorId;
use crate::game::view::{MapKnown, MapSite, SystemMapView};
use crate::render::sprite_registry::MapIcon;
use crate::render::ui::widgets::{bar, label, text_width, Ink, Rich};
use crate::render::ui::{filled, theme, Align, Rect, UiElement};

/// How big a mark is.
const MARK: i32 = 32;
/// How big a ship's is.
const SHIP: i32 = 20;
/// Units between two rings.
const RING: u32 = 50;
/// Units left clear beyond the farthest a site can be.
const BEYOND: u32 = 12;
/// Pixels between the dots of the line to the site chosen, and of a ring.
const DOTS: i32 = 9;
const NAME_H: i32 = 18;

/// The pixel of map place `at`.
fn pixel(view: &SystemMapView, plot: Rect, (x, y): (i32, i32)) -> (i32, i32) {
    let (cx, cy) = plot.centre();
    let across = 2 * (view.radius + BEYOND) as i32;
    let to = |v: i32| v * plot.w as i32 / across;
    (cx + to(x), cy + to(y))
}

fn square((x, y): (i32, i32), side: i32) -> Rect {
    Rect::new(x - side / 2, y - side / 2, side, side)
}

fn mark(view: &SystemMapView, plot: Rect, site: &MapSite) -> Rect {
    square(pixel(view, plot, site.coords), MARK)
}

/// The site whose mark is at pixel `(x, y)`.
pub fn site_at(view: &SystemMapView, plot: Rect, (x, y): (i32, i32)) -> Option<SectorId> {
    let mut all = view.sites.iter();
    all.find(|s| mark(view, plot, s).contains(x, y))
        .map(|s| s.id)
}

pub fn elements(
    view: &SystemMapView,
    icons: &MapIcons,
    plot: Rect,
    chosen: SectorId,
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let mut out = vec![round(plot, theme::SPACE, theme::EDGE, theme::RADIUS)];
    out.extend(rings(view, plot));
    if let Some(site) = view.site(chosen) {
        out.extend(course(view, plot, site));
    }
    let under = cursor.and_then(|at| site_at(view, plot, at));
    for site in &view.sites {
        let on = (site.id == chosen, Some(site.id) == under);
        out.extend(site_mark(icons, mark(view, plot, site), site, on));
    }
    let ships = ship_marks(view, plot);
    out.extend(ships.iter().map(|r| UiElement::Sprite {
        x: r.x,
        y: r.y,
        size: r.w,
        sprite: icons.get(MapIcon::Ship),
    }));
    out.extend(names(view, plot, chosen, &ships));
    out
}

fn round(rect: Rect, fill: theme::Rgba, edge: theme::Rgba, radius: u32) -> UiElement {
    UiElement::Frame {
        rect,
        fill,
        edge,
        radius,
        raised: false,
    }
}

/// The rings round home and how far out each is.
fn rings(view: &SystemMapView, plot: Rect) -> Vec<UiElement> {
    let mut out = Vec::new();
    let home = pixel(view, plot, (0, 0));
    for n in (1..=view.radius / RING).rev() {
        let far = (n * RING) as i32;
        let out_to = pixel(view, plot, (far, 0)).0 - home.0;
        out.extend(ring(home, out_to));
        let says = Rect::new(home.0 - 20, home.1 - out_to + 3, 40, 16);
        let far = far.to_string();
        out.push(label(
            says,
            Align::Centre,
            theme::SMALL,
            theme::TEXT_OFF,
            far,
        ));
    }
    out
}

/// A dotted circle `far` pixels round `middle`.
fn ring(middle: (i32, i32), far: i32) -> impl Iterator<Item = UiElement> {
    let around = std::f32::consts::TAU * far as f32;
    let dots = (around / DOTS as f32).max(1.0) as u32;
    (0..dots).map(move |n| {
        let (sin, cos) = (std::f32::consts::TAU * n as f32 / dots as f32).sin_cos();
        let along = |v: f32| (v * far as f32).round() as i32;
        filled(
            square((middle.0 + along(cos), middle.1 + along(sin)), 2),
            theme::EDGE,
        )
    })
}

/// Dots from the ship to `site`, clear of the marks at both ends.
fn course(view: &SystemMapView, plot: Rect, site: &MapSite) -> Vec<UiElement> {
    let from = view.from.as_ref().map_or((0, 0), |s| s.coords);
    let (a, b) = (pixel(view, plot, from), pixel(view, plot, site.coords));
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let long = ((dx * dx + dy * dy) as f32).sqrt() as i32;
    let clear = MARK / 2 + 6;
    let dots = (clear..long - clear).step_by(DOTS as usize);
    dots.map(|at| {
        let on = (a.0 + dx * at / long, a.1 + dy * at / long);
        filled(square(on, 2), theme::ACCENT_EDGE)
    })
    .collect()
}

/// A site's mark: a faint disc with a question mark for a blip; its kind's
/// picture, on a plain back until it is resolved; how far it is scanned
/// under it until then.
fn site_mark(
    icons: &MapIcons,
    r: Rect,
    site: &MapSite,
    (chosen, hovered): (bool, bool),
) -> Vec<UiElement> {
    let mut out = Vec::new();
    if chosen || hovered {
        let edge = match chosen {
            true => theme::ACCENT_EDGE,
            false => theme::WINDOW_EDGE,
        };
        let r = Rect::new(r.x - 5, r.y - 5, MARK + 10, MARK + 10);
        out.push(round(r, theme::SURFACE_OFF, edge, theme::WINDOW_RADIUS));
    }
    match kind(site) {
        None => {
            let disc = theme::faint(theme::SITE);
            out.push(round(r, disc, disc, r.w / 2));
            out.push(label(r, Align::Centre, theme::TITLE, theme::SITE, "?"));
        }
        Some(kind) => {
            if let MapKnown::Rough(_) = site.known {
                let disc = theme::faint(Ink::of_site(kind).color());
                out.push(round(r, theme::TRACK, disc, r.w / 2));
            }
            let inset = match site.known {
                MapKnown::Rough(_) => 6,
                _ => 0,
            };
            out.push(UiElement::Sprite {
                x: r.x + inset,
                y: r.y + inset,
                size: r.w - 2 * inset as u32,
                sprite: icons.get(MapIcon::of(kind)),
            });
        }
    }
    if !matches!(site.known, MapKnown::Resolved { .. }) {
        let at = Rect::new(r.x, r.bottom() + 1, r.w as i32, 6);
        let fill = match site.scanning {
            true => theme::ACCENT_EDGE,
            false => theme::TEXT_OFF,
        };
        out.extend(bar(at, (site.scanned.into(), 100), fill));
    }
    out
}

/// A box for each ship at the corner of where it is, side by side.
fn ship_marks(view: &SystemMapView, plot: Rect) -> Vec<Rect> {
    let mut out = Vec::new();
    for (i, ship) in view.ships.iter().enumerate() {
        let before = view.ships[..i].iter();
        let beside = before.filter(|s| s.sector == ship.sector).count() as i32;
        let (x, y) = pixel(view, plot, ship.coords);
        let at = (x + MARK / 2 + 6 + beside * SHIP, y - MARK / 2 - 2);
        out.push(square(at, SHIP));
    }
    out
}

/// Each site's name beside its mark, wherever that covers no mark and no
/// other name; the chosen one's first. One with no such place goes without.
fn names(view: &SystemMapView, plot: Rect, chosen: SectorId, ships: &[Rect]) -> Vec<UiElement> {
    let marks = view.sites.iter().map(|s| {
        let m = mark(view, plot, s);
        Rect { h: m.h + 8, ..m }
    });
    let mut taken: Vec<Rect> = marks.chain(ships.iter().copied()).collect();
    let (first, rest): (Vec<_>, Vec<_>) = view.sites.iter().partition(|s| s.id == chosen);
    let mut out = Vec::new();
    for site in first.into_iter().chain(rest) {
        let says = short_name(site);
        let w = text_width(&says, theme::SMALL) + 6;
        let m = mark(view, plot, site);
        let (cx, cy) = m.centre();
        let places = [
            Rect::new(cx - w / 2, m.bottom() + 9, w, NAME_H),
            Rect::new(cx - w / 2, m.y - NAME_H - 6, w, NAME_H),
            Rect::new(m.right() + 7, cy - NAME_H / 2, w, NAME_H),
            Rect::new(m.x - w - 7, cy - NAME_H / 2, w, NAME_H),
        ];
        let inside = |r: &Rect| {
            r.x > plot.x && r.y > plot.y && r.right() < plot.right() && r.bottom() < plot.bottom()
        };
        let clear = |r: &Rect| inside(r) && taken.iter().all(|t| !overlap(*t, *r));
        if let Some(at) = places.into_iter().find(clear) {
            taken.push(at);
            let look = theme::TEXT_DIM;
            out.push(label(at, Align::Centre, theme::SMALL, look, says));
        }
    }
    out
}

/// What a site is called beside its mark.
fn short_name(site: &MapSite) -> Rich {
    match site.known {
        MapKnown::Blip => "Unknown".into(),
        MapKnown::Rough(kind) => Rich::inked(format!("{}?", kind.words()), Ink::of_site(kind)),
        MapKnown::Resolved { .. } => name(site),
    }
}

fn overlap(a: Rect, b: Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}
