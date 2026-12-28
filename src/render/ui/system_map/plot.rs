//! The plot: the sun, the planets and moons with the ways they go round,
//! the belts, a mark for each site and ship, their names where they lie
//! clear of one another, and a line from the ship to what is chosen.

use super::camera::MapCamera;
use super::globe::globe;
use super::scene::{mark_of, marks, radius, Mark};
use super::{crumbs, kind, name, MapIcons, MapPick};
use crate::game::sector::{Body, BodyId, BodyKind, SectorId};
use crate::game::sensors::{Hearing, PingAim};
use crate::game::view::{MapKnown, MapSite, SystemMapView};
use crate::render::sprite_registry::MapIcon;
use crate::render::ui::console::see_through;
use crate::render::ui::shape::Shape;
use crate::render::ui::widgets::{bar, label, text_width, Ink, Rich};
use crate::render::ui::{filled, theme, Align, Rect, UiElement};

/// How big a ship's mark is.
const SHIP: i32 = 20;
const NAME_H: i32 = 18;

pub fn elements(
    view: &SystemMapView,
    icons: &MapIcons,
    plot: Rect,
    (cam, chosen, aim): (&MapCamera, MapPick, Option<PingAim>),
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let mut out = vec![round(plot, theme::SPACE, theme::EDGE, theme::CUT)];
    let inner = plot.inset(1, 1);
    out.extend(ways(view, inner, cam));
    out.extend(aim.map(|aim| super::aim::cone(view, inner, cam, aim)));
    let marks = marks(view, plot, cam);
    let on = mark_of(view, cam, &marks, chosen);
    if let Some(to) = target_place(view, chosen) {
        out.extend(course(view, inner, cam, to));
    }
    let sun = view.bodies.first().map_or((0, 0), |b| b.coords);
    for (id, body) in (0..).map(BodyId).zip(&view.bodies) {
        let far = radius(view, cam, id);
        let middle = cam.pixel(plot, body.coords);
        let there = marks.iter().any(|m| m.pick == MapPick::Body(id));
        // One larger than the plot shows though its middle is outside.
        let large = far > 24 && body.kind != BodyKind::Belt;
        let shape = (there || large).then(|| globe(body, inner, middle, far, sun));
        out.extend(
            shape
                .filter(|s| s.rect.w > 0 && s.rect.h > 0)
                .map(UiElement::Shape),
        );
    }
    let under = cursor.and_then(|at| super::scene::pick_at(&marks, at));
    let mut taken = crumbs::covers(view, plot, cam);
    for mark in &marks {
        let chosen = on.is_some_and(|m| m.pick == mark.pick);
        if chosen || under == Some(mark.pick) {
            let edge = match chosen {
                true => theme::ACCENT_EDGE,
                false => theme::WINDOW_EDGE,
            };
            out.extend(corners(mark.rect.inset(-6, -6), edge));
        }
        match mark.pick {
            MapPick::Site(id) => {
                out.extend(
                    view.site(id)
                        .map(|s| site_mark(icons, mark.rect, s))
                        .into_iter()
                        .flatten(),
                );
            }
            MapPick::Body(_) => {
                let (badge, r) = count(mark);
                out.extend(badge);
                taken.extend(r);
            }
        }
    }
    let ships = ship_marks(view, plot, cam, &marks);
    let home = home_mark(view, cam, &marks);
    let icon = |r: &Rect, icon| UiElement::Sprite {
        x: r.x,
        y: r.y,
        size: r.w,
        sprite: icons.get(icon),
        tint: None,
    };
    out.extend(ships.iter().map(|r| icon(r, MapIcon::Ship)));
    out.extend(home.iter().map(|r| icon(r, MapIcon::Home)));
    taken.extend(ships.into_iter().chain(home));
    taken.extend(marks.iter().map(|m| Rect {
        h: m.rect.h + 8,
        ..m.rect
    }));
    out.extend(names(view, inner, &marks, on, taken));
    out
}

fn round(rect: Rect, fill: theme::Rgba, edge: theme::Rgba, cut: u32) -> UiElement {
    UiElement::Frame {
        rect,
        fill,
        edge,
        cut,
        raised: false,
    }
}

/// Whether a circle `far` pixels round `middle` crosses `r`.
fn crosses(r: Rect, middle: (i32, i32), far: i32) -> bool {
    let away = |x: i32, y: i32| f64::from(x - middle.0).hypot(f64::from(y - middle.1));
    let near = away(
        middle.0.clamp(r.x, r.right()),
        middle.1.clamp(r.y, r.bottom()),
    );
    let sides = [
        (r.x, r.y),
        (r.right(), r.y),
        (r.x, r.bottom()),
        (r.right(), r.bottom()),
    ];
    let most = sides
        .map(|(x, y)| away(x, y))
        .into_iter()
        .fold(0.0, f64::max);
    (near..=most).contains(&f64::from(far))
}

/// The circles everything goes round on, and the belts.
fn ways(view: &SystemMapView, plot: Rect, cam: &MapCamera) -> Vec<UiElement> {
    let line = see_through(theme::HOLO, 70);
    let way = |body: &Body| {
        let round = view.body(body.parent?)?;
        let middle = cam.pixel(plot, round.coords);
        let far = cam.long(body.orbit);
        // Too small to be seen, or far outside.
        if far < 24 || !crosses(plot.inset(-40, -40), middle, far) {
            return None;
        }
        Some(UiElement::Shape(match body.kind {
            BodyKind::Belt => {
                let wide = cam.long(620).clamp(10, 60_000) as u16;
                let rocks = see_through(theme::ORE, 190);
                Shape::belt(plot, middle, far, wide, rocks)
            }
            _ => Shape::orbit(plot, middle, far, line),
        }))
    };
    view.bodies.iter().filter_map(way).collect()
}

/// Where the ship goes, under way; else where what is chosen is.
fn target_place(view: &SystemMapView, chosen: MapPick) -> Option<(i32, i32)> {
    let trip = view.from.as_ref().and_then(|s| s.trip.as_ref());
    if let Some(trip) = trip {
        return view.site(trip.bound_for()).map(|s| s.coords);
    }
    match chosen {
        MapPick::Site(id) => view.site(id).map(|s| s.coords),
        MapPick::Body(id) => view.orbit(id).map(|s| s.coords),
    }
}

/// The part of the line from `a` to `b` that is in `r`.
fn clipped(r: Rect, a: (i32, i32), b: (i32, i32)) -> Option<((i32, i32), (i32, i32))> {
    let (ax, ay) = (f64::from(a.0), f64::from(a.1));
    let (dx, dy) = (f64::from(b.0) - ax, f64::from(b.1) - ay);
    let (mut from, mut to) = (0.0_f64, 1.0_f64);
    let sides = [
        (-dx, ax - f64::from(r.x)),
        (dx, f64::from(r.right() - 1) - ax),
        (-dy, ay - f64::from(r.y)),
        (dy, f64::from(r.bottom() - 1) - ay),
    ];
    for (p, q) in sides {
        if p == 0.0 && q < 0.0 {
            return None;
        } else if p < 0.0 {
            from = from.max(q / p);
        } else if p > 0.0 {
            to = to.min(q / p);
        }
    }
    let at = |t: f64| ((ax + dx * t).round() as i32, (ay + dy * t).round() as i32);
    (from < to).then(|| (at(from), at(to)))
}

/// The way from the ship to map place `to`, clear of the marks at both ends.
fn course(view: &SystemMapView, plot: Rect, cam: &MapCamera, to: (i32, i32)) -> Option<UiElement> {
    let from = view.from.as_ref().map_or((0, 0), |s| s.coords);
    let (a, b) = (cam.pixel(plot, from), cam.pixel(plot, to));
    let (dx, dy) = (f64::from(b.0 - a.0), f64::from(b.1 - a.1));
    let long = dx.hypot(dy);
    let clear = 22.0;
    if long <= 2.0 * clear {
        return None;
    }
    let on = |at: f64| (a.0 + (dx * at / long) as i32, a.1 + (dy * at / long) as i32);
    let (a, b) = clipped(plot, on(clear), on(long - clear))?;
    let line = Shape::line(a, b, theme::HEAT);
    Some(UiElement::Shape(line.width(6).glow(6)))
}

/// The corners of `r` alone, as a sight has them.
fn corners(r: Rect, color: theme::Rgba) -> impl Iterator<Item = UiElement> {
    const LONG: i32 = 10;
    const THICK: i32 = 2;
    let sides = |long: i32, thick: i32| {
        [
            (r.x, r.y),
            (r.right() - long, r.y),
            (r.x, r.bottom() - thick),
            (r.right() - long, r.bottom() - thick),
        ]
        .map(|(x, y)| Rect::new(x, y, long, thick))
    };
    let all = [sides(LONG, THICK), sides(THICK, LONG)];
    all.into_iter().flatten().map(move |r| filled(r, color))
}

/// How many known sites are folded into a body, in a chip at its lower
/// right; none for none.
fn count(mark: &Mark) -> (Vec<UiElement>, Option<Rect>) {
    if mark.folded == 0 {
        return (Vec::new(), None);
    }
    let says = mark.folded.to_string();
    let w = text_width(&says, theme::SMALL) + 10;
    let r = Rect::new(mark.rect.right() - 4, mark.rect.bottom() - 10, w, 17);
    let mut out = vec![round(r, theme::SURFACE, theme::SITE, 3)];
    out.push(label(r, Align::Centre, theme::SMALL, theme::TEXT, says));
    (out, Some(r))
}

/// A site's mark: a faint disc with a question mark for a blip; its kind's
/// picture, on a plain back until it is resolved; under a blip how far its
/// kind is worked out.
fn site_mark(icons: &MapIcons, r: Rect, site: &MapSite) -> Vec<UiElement> {
    let mut out = Vec::new();
    match kind(site) {
        None => {
            let disc = theme::faint(theme::SITE);
            out.push(round(r, disc, disc, r.w / 2));
            out.push(label(r, Align::Centre, theme::BODY, theme::SITE, "?"));
        }
        Some(kind) => {
            let rough = matches!(site.known, MapKnown::Rough(_));
            if rough {
                let disc = theme::faint(Ink::of_site(kind).color());
                out.push(round(r, theme::TRACK, disc, r.w / 2));
            }
            let inset = if rough { r.w as i32 / 5 } else { 0 };
            out.extend(MapIcon::of(kind).map(|icon| UiElement::Sprite {
                x: r.x + inset,
                y: r.y + inset,
                size: r.w - 2 * inset as u32,
                sprite: icons.get(icon),
                tint: None,
            }));
        }
    }
    if site.known == MapKnown::Blip {
        let at = Rect::new(r.x, r.bottom() + 1, r.w as i32, 6);
        let fill = match site.hearing {
            Hearing::WorkedOn => theme::ACCENT_EDGE,
            _ => theme::TEXT_OFF,
        };
        out.extend(bar(at, (site.scanned.into(), 100), fill));
    }
    out
}

/// A box for each ship at the corner of where it is, side by side.
fn ship_marks(view: &SystemMapView, plot: Rect, cam: &MapCamera, marks: &[Mark]) -> Vec<Rect> {
    let mut out: Vec<Rect> = Vec::new();
    for ship in &view.ships {
        let mut at = match mark_of(view, cam, marks, MapPick::Site(ship.sector)) {
            Some(mark) => Rect::new(mark.rect.right() + 2, mark.rect.y - 12, SHIP, SHIP),
            None if ship.trip.is_some() => {
                let (x, y) = cam.pixel(plot, ship.coords);
                if !plot.inset(SHIP, SHIP).contains(x, y) {
                    continue;
                }
                Rect::new(x - SHIP / 2, y - SHIP / 2, SHIP, SHIP)
            }
            None => continue,
        };
        while out.contains(&at) {
            at.x += SHIP;
        }
        out.push(at);
    }
    out
}

/// Home's picture by what it is folded into: where it is, is always seen.
fn home_mark(view: &SystemMapView, cam: &MapCamera, marks: &[Mark]) -> Option<Rect> {
    let mark = mark_of(view, cam, marks, MapPick::Site(SectorId::HOME))?;
    let folded = mark.pick != MapPick::Site(SectorId::HOME);
    folded.then(|| Rect::new(mark.rect.x - SHIP - 2, mark.rect.y - 12, SHIP, SHIP))
}

/// Each name by its mark, wherever that covers no mark and no other name;
/// the chosen one's first, then the bodies'. One with no such place goes
/// without.
fn names(
    view: &SystemMapView,
    plot: Rect,
    marks: &[Mark],
    chosen: Option<Mark>,
    mut taken: Vec<Rect>,
) -> Vec<UiElement> {
    let mut out = Vec::new();
    let mut order: Vec<&Mark> = marks.iter().collect();
    order.sort_by_key(|m| (Some(**m) != chosen, matches!(m.pick, MapPick::Site(_))));
    for mark in order {
        let (says, color): (Rich, _) = match mark.pick {
            MapPick::Site(id) => match view.site(id) {
                Some(site) => (short_name(site), theme::TEXT_DIM),
                None => continue,
            },
            MapPick::Body(id) => {
                let name = view.body(id).map_or("", |b| b.name.as_str());
                (name.into(), theme::TEXT)
            }
        };
        let w = text_width(&says, theme::SMALL) + 6;
        let m = mark.rect;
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
            out.push(label(at, Align::Centre, theme::SMALL, color, says));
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
