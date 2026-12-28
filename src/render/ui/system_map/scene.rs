//! What is on the plot and where, at the camera's zoom. A body's sites are
//! folded into it, as a number by it, until the zoom gives each room of its
//! own; so are a planet's moons.

use super::camera::{MapCamera, ROUND};
use super::MapPick;
use crate::game::sector::{BodyId, BodyKind, SectorId};
use crate::game::view::SystemMapView;
use crate::render::ui::Rect;

/// Pixels the sites round a body need, from its middle, to be told apart.
const ROOM: i32 = 96;
/// The least a body's mark is to be clicked on.
const LEAST: i32 = 22;

/// Something to be seen and clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mark {
    pub pick: MapPick,
    pub rect: Rect,
    /// How many known sites are folded into it.
    pub folded: usize,
}

pub fn square((x, y): (i32, i32), side: i32) -> Rect {
    Rect::new(x - side / 2, y - side / 2, side, side)
}

/// How many pixels body `id` is from its middle to its rim: as large as it
/// is, but never too small to be seen.
pub fn radius(view: &SystemMapView, cam: &MapCamera, id: BodyId) -> i32 {
    let Some(body) = view.body(id) else {
        return 0;
    };
    let least = match body.kind {
        BodyKind::Sun => 14,
        BodyKind::Giant => 11,
        BodyKind::Planet => 8,
        BodyKind::Moon | BodyKind::Belt => 6,
    };
    cam.long(body.size.into()).max(least)
}

/// Whether moon `id` is too near its planet to be told from it.
fn is_hidden(view: &SystemMapView, cam: &MapCamera, id: BodyId) -> bool {
    let body = view.body(id).filter(|b| b.kind == BodyKind::Moon);
    body.is_some_and(|b| {
        let planet = b.parent.map_or(0, |p| radius(view, cam, p));
        cam.long(b.orbit) < planet + 18
    })
}

/// The body that what is by `by` is folded into; `None` with room for it.
pub fn folded_into(view: &SystemMapView, cam: &MapCamera, by: BodyId) -> Option<BodyId> {
    let body = view.body(by)?;
    let far = u32::from(body.size) + ROUND;
    if body.kind == BodyKind::Belt || cam.long(far) >= ROOM {
        return None;
    }
    Some(match body.parent {
        Some(planet) if is_hidden(view, cam, by) => planet,
        _ => by,
    })
}

/// Everything in `plot`: the bodies, then the sites, on top.
pub fn marks(view: &SystemMapView, plot: Rect, cam: &MapCamera) -> Vec<Mark> {
    let inside = |(x, y): (i32, i32)| plot.contains(x, y);
    let mut out = Vec::new();
    let known = view.sites.iter().filter(|s| !s.is_orbit());
    let hosts: Vec<Option<BodyId>> = known
        .clone()
        .map(|s| folded_into(view, cam, s.by))
        .collect();
    for (id, body) in (0..).map(BodyId).zip(&view.bodies) {
        let at = cam.pixel(plot, body.coords);
        if body.kind == BodyKind::Belt || is_hidden(view, cam, id) || !inside(at) {
            continue;
        }
        let side = (2 * radius(view, cam, id)).max(LEAST);
        let sites = known.clone().zip(&hosts);
        let folded = sites.filter(|(s, host)| **host == Some(id) && s.id != SectorId::HOME);
        out.push(Mark {
            pick: MapPick::Body(id),
            rect: square(at, side),
            folded: folded.count(),
        });
    }
    let side = (cam.scale() * 8.0).clamp(20.0, 32.0) as i32;
    for (site, host) in known.zip(&hosts) {
        let at = cam.pixel(plot, site.coords);
        if host.is_none() && plot.inset(side / 2, side / 2).contains(at.0, at.1) {
            out.push(Mark {
                pick: MapPick::Site(site.id),
                rect: square(at, side),
                folded: 0,
            });
        }
    }
    out
}

/// The mark that `pick` is on: its own, or that of what it is folded into.
pub fn mark_of(
    view: &SystemMapView,
    cam: &MapCamera,
    marks: &[Mark],
    pick: MapPick,
) -> Option<Mark> {
    let by = match pick {
        MapPick::Site(id) => view.site(id).map(|s| (s.by, s.is_orbit())),
        MapPick::Body(id) => Some((id, true)),
    };
    let find = |pick| marks.iter().find(|m| m.pick == pick).copied();
    let (by, itself) = by?;
    if let Some(mark) = find(pick) {
        return Some(mark);
    }
    match itself {
        true => find(MapPick::Body(by)).or_else(|| {
            let planet = view.body(by).and_then(|b| b.parent)?;
            is_hidden(view, cam, by)
                .then(|| find(MapPick::Body(planet)))
                .flatten()
        }),
        false => find(MapPick::Body(folded_into(view, cam, by)?)),
    }
}

/// What is at pixel `(x, y)`: the last drawn, so the topmost.
pub fn pick_at(marks: &[Mark], (x, y): (i32, i32)) -> Option<MapPick> {
    let mut under = marks.iter().rev().filter(|m| m.rect.contains(x, y));
    under.next().map(|m| m.pick)
}
