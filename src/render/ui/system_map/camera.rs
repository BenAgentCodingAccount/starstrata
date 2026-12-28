//! What part of the system the plot shows and how large: from the whole of
//! it down to the sites round one moon, without a step between.

use crate::game::sector::{BodyId, BodyKind};
use crate::game::view::SystemMapView;
use crate::render::ui::Rect;

/// Pixels to a map unit at the closest.
const CLOSEST: f64 = 9.0;
/// Map units round a body that its sites lie within, past its ground.
pub(super) const ROUND: u32 = 62;
/// What a notch of the wheel zooms by.
const NOTCH: f64 = 1.25;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapCamera {
    /// The map place in the middle of the plot.
    x: f64,
    y: f64,
    /// Pixels to a map unit.
    scale: f64,
}

fn half(plot: Rect) -> f64 {
    f64::from(plot.w.min(plot.h)) / 2.0
}

/// How far out the last planet goes, with some room.
fn whole_far(view: &SystemMapView) -> f64 {
    let round_sun = |b: &&crate::game::sector::Body| b.parent == Some(BodyId::SUN);
    let far = view.bodies.iter().filter(round_sun).map(|b| b.orbit).max();
    f64::from(far.unwrap_or(100)) * 1.06
}

impl MapCamera {
    /// The whole system.
    pub fn whole(view: &SystemMapView, plot: Rect) -> Self {
        let sun = view.bodies.first().map_or((0, 0), |b| b.coords);
        Self::round(sun, whole_far(view), plot)
    }

    /// `id` and what goes round it: the sun's planets, a planet's moons,
    /// the sites by a moon.
    pub fn on(view: &SystemMapView, plot: Rect, id: BodyId) -> Self {
        let Some(body) = view.body(id) else {
            return Self::whole(view, plot);
        };
        if matches!(body.kind, BodyKind::Sun | BodyKind::Belt) {
            return Self::whole(view, plot);
        }
        let moons = view.bodies.iter().filter(|b| b.parent == Some(id));
        let out = moons.map(|b| b.orbit).max().unwrap_or(0);
        let far = out + u32::from(body.size) + ROUND + 18;
        Self::round(body.coords, far.into(), plot)
    }

    /// Where the ship the map is seen from is: its moon or planet, or, under
    /// way, both ends of its trip. Home without one.
    pub fn ship(view: &SystemMapView, plot: Rect) -> Self {
        let Some(ship) = &view.from else {
            return Self::on(view, plot, BodyId::HOME_MOON);
        };
        let place = |id| view.site(id).map(|s| s.coords);
        let ends = ship.trip.as_ref();
        let Some((a, b)) = ends.and_then(|t| place(t.from).zip(place(t.to))) else {
            return Self::on(view, plot, ship.by);
        };
        let long = f64::from(a.0 - b.0).hypot(f64::from(a.1 - b.1));
        let middle = ((a.0 + b.0) / 2, (a.1 + b.1) / 2);
        Self::round(middle, long * 0.65 + 40.0, plot)
    }

    fn round((x, y): (i32, i32), far: f64, plot: Rect) -> Self {
        Self {
            x: x.into(),
            y: y.into(),
            scale: half(plot) / far,
        }
    }

    pub fn scale(&self) -> f64 {
        self.scale
    }

    /// `units` of the map in pixels.
    pub fn long(&self, units: u32) -> i32 {
        (f64::from(units) * self.scale).round() as i32
    }

    /// The pixel of map place `at`.
    pub fn pixel(&self, plot: Rect, (x, y): (i32, i32)) -> (i32, i32) {
        let (cx, cy) = plot.centre();
        let to = |v: i32, mid: f64| ((f64::from(v) - mid) * self.scale).round() as i32;
        (cx + to(x, self.x), cy + to(y, self.y))
    }

    /// Kept to the system, and no closer or farther than makes sense.
    fn kept(self, view: &SystemMapView, plot: Rect) -> Self {
        let far = whole_far(view);
        let sun = view.bodies.first().map_or((0, 0), |b| b.coords);
        let near = |v: f64, sun: i32| v.clamp(f64::from(sun) - far, f64::from(sun) + far);
        Self {
            x: near(self.x, sun.0),
            y: near(self.y, sun.1),
            scale: self.scale.clamp(half(plot) / far, CLOSEST),
        }
    }

    /// Closer by `notches` of the wheel (farther if below 0); what is under
    /// pixel `about` stays there.
    pub fn zoomed(self, view: &SystemMapView, plot: Rect, notches: i32, about: (i32, i32)) -> Self {
        let scale = self.scale * NOTCH.powi(notches);
        let scale = Self { scale, ..self }.kept(view, plot).scale;
        let (cx, cy) = plot.centre();
        let off = |at: i32, mid: i32| f64::from(at - mid) * (1.0 / self.scale - 1.0 / scale);
        let to = Self {
            x: self.x + off(about.0, cx),
            y: self.y + off(about.1, cy),
            scale,
        };
        to.kept(view, plot)
    }

    /// Dragged by so many pixels.
    pub fn dragged(self, view: &SystemMapView, plot: Rect, (dx, dy): (i32, i32)) -> Self {
        let to = Self {
            x: self.x - f64::from(dx) / self.scale,
            y: self.y - f64::from(dy) / self.scale,
            ..self
        };
        to.kept(view, plot)
    }

    /// On its way to `to`, with `left` (0 to 1) of the way to go. Whatever
    /// both have at the same pixel stays there all the way.
    pub fn toward(self, to: Self, left: f64) -> Self {
        let ratio = self.scale / to.scale;
        let scale = to.scale * ratio.powf(left);
        let left = match (ratio - 1.0).abs() < 1e-3 {
            true => left,
            false => (1.0 / scale - 1.0 / to.scale) / (1.0 / self.scale - 1.0 / to.scale),
        };
        Self {
            x: to.x + (self.x - to.x) * left,
            y: to.y + (self.y - to.y) * left,
            scale,
        }
    }

    /// Whether it looks the same as `other`.
    pub fn is_at(&self, other: &Self) -> bool {
        let off = (self.x - other.x).hypot(self.y - other.y) * other.scale;
        off < 0.5 && (self.scale / other.scale - 1.0).abs() < 1e-3
    }

    /// What it looks at, from the sun inwards: the sun alone, or the planet
    /// the view is filled by, and the moon.
    pub fn path(&self, view: &SystemMapView, plot: Rect) -> Vec<BodyId> {
        let shows = half(plot) / self.scale;
        let away = |b: &crate::game::sector::Body| {
            (f64::from(b.coords.0) - self.x).hypot(f64::from(b.coords.1) - self.y)
        };
        let nearest = |of: &dyn Fn(&crate::game::sector::Body) -> bool| {
            let all = (0..).map(BodyId).zip(&view.bodies);
            all.filter(|(_, b)| of(b))
                .min_by(|a, b| away(a.1).total_cmp(&away(b.1)))
        };
        let mut path = vec![BodyId::SUN];
        let planet =
            |b: &crate::game::sector::Body| matches!(b.kind, BodyKind::Planet | BodyKind::Giant);
        let Some((planet, _)) =
            nearest(&planet).filter(|(_, b)| shows < 2200.0 && away(b) < 1400.0)
        else {
            return path;
        };
        path.push(planet);
        let moon = nearest(&|b| b.parent == Some(planet));
        let close = |b: &crate::game::sector::Body| {
            let on_planet = view.body(planet).map_or(f64::MAX, away);
            shows < 160.0 && away(b) < 110.0 && away(b) < on_planet
        };
        path.extend(moon.filter(|(_, b)| close(b)).map(|(id, _)| id));
        path
    }
}
