//! The UI's shapes ([`Shape`]) on the CPU: what `gpu/shape.wgsl` works out
//! at each pixel, standing still (a console here never boots, and nothing
//! drifts or throbs). Keep the two alike.

use super::canvas::Canvas;
use super::framebuffer::Color;
use crate::render::ui::shape::{Kind, Shape};
use crate::render::ui::theme::Rgba;
use crate::render::ui::Rect;

/// Red, green, blue and opacity, 0 to 1, not premultiplied.
type Pixel = [f32; 4];
type Point = (f32, f32);

const TAU: f32 = std::f32::consts::TAU;
const CLEAR: Pixel = [0.0; 4];

fn pixel(c: Rgba) -> Pixel {
    [c.0, c.1, c.2, c.3].map(|v| f32::from(v) / 255.0)
}

fn color(p: Pixel) -> Color {
    let [r, g, b, a] = p.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
    Color { r, g, b, a }
}

/// `p` at `k` of its opacity.
fn faded(p: Pixel, k: f32) -> Pixel {
    [p[0], p[1], p[2], p[3] * k]
}

fn over(under: Pixel, top: Pixel) -> Pixel {
    let a = top[3] + under[3] * (1.0 - top[3]);
    if a <= 0.0 {
        return CLEAR;
    }
    let mix = |i: usize| (top[i] * top[3] + under[i] * under[3] * (1.0 - top[3])) / a;
    [mix(0), mix(1), mix(2), a]
}

fn inside(d: f32) -> f32 {
    (0.5 - d).clamp(0.0, 1.0)
}

fn glow_at(d: f32, reach: f32) -> f32 {
    if reach <= 0.0 {
        return 0.0;
    }
    let k = (1.0 - d.max(0.0) / reach).clamp(0.0, 1.0);
    k * k * 0.42
}

fn shine(c: Pixel, d: f32, reach: f32) -> Pixel {
    faded(c, inside(d).max(glow_at(d, reach)))
}

/// A shape's numbers, as the pixels want them.
struct Drawn {
    shape: Shape,
    size: Point,
    on: Pixel,
    off: Pixel,
    reach: f32,
    width: f32,
    n: f32,
}

impl Drawn {
    fn of(shape: &Shape) -> Self {
        Self {
            shape: *shape,
            size: (shape.rect.w as f32, shape.rect.h as f32),
            on: pixel(shape.color),
            off: pixel(shape.second),
            reach: f32::from(shape.glow),
            width: f32::from(shape.width) * 0.25,
            n: f32::from(shape.n),
        }
    }

    /// The pixel whose middle is `p` from the box's top left corner.
    fn at(&self, p: Point) -> Pixel {
        match self.shape.kind {
            Kind::Plate { cuts } => self.plate(p, cuts.map(f32::from)),
            Kind::Arc {
                start,
                sweep,
                filled,
            } => self.arc(
                p,
                (f32::from(start) / 360.0, f32::from(sweep) / 360.0),
                f32::from(filled) / 1000.0,
            ),
            Kind::Line { from, to } => {
                let f = |p: (i16, i16)| (f32::from(p.0), f32::from(p.1));
                self.line(p, f(from), f(to))
            }
            Kind::Meter { filled, slant } => {
                self.meter(p, f32::from(filled) / 1000.0, slant.into())
            }
            Kind::Fade { across } => {
                let k = if across {
                    p.0 / self.size.0.max(1.0)
                } else {
                    p.1 / self.size.1.max(1.0)
                };
                let k = k.clamp(0.0, 1.0);
                let mix = |i: usize| self.on[i] + (self.off[i] - self.on[i]) * k;
                faded([mix(0), mix(1), mix(2), mix(3)], self.boxed(p))
            }
            Kind::Scan => {
                let fine = if (p.1 / 3.0).fract() < 0.34 {
                    0.55
                } else {
                    0.0
                };
                faded(self.on, fine * self.boxed(p))
            }
            Kind::Grid { step } => self.crosses(p, f32::from(step).max(4.0)),
            Kind::Sweep => self.sweep(p),
            Kind::Pulse { rate } => self.pulse(p, f32::from(rate)),
            Kind::Boot => CLEAR,
            Kind::Lock => self.lock(p),
            Kind::Orbit { middle, far, wide } => {
                let q = (p.0 - middle.0 as f32, p.1 - middle.1 as f32);
                faded(self.orbit(q, far as f32, wide.into()), self.boxed(p))
            }
            Kind::Orb { middle, far, light } => {
                let q = (p.0 - middle.0 as f32, p.1 - middle.1 as f32);
                let angle = f32::from(light) / 360.0 * TAU;
                faded(self.orb(q, (far as f32).max(1.0), angle), self.boxed(p))
            }
            Kind::Cone { middle, far, angle } => {
                let q = (p.0 - middle.0 as f32, p.1 - middle.1 as f32);
                let turn = f32::from(angle) / 65536.0;
                faded(self.cone(q, (far as f32).max(1.0), turn), self.boxed(p))
            }
        }
    }

    /// How much of the pixel is in the box.
    fn boxed(&self, p: Point) -> f32 {
        let x = (-p.0).max(p.0 - self.size.0);
        inside(x.max((-p.1).max(p.1 - self.size.1)))
    }

    /// Pixels out from the edge of the box with its corners cut off.
    fn plate_edge(&self, p: Point, cuts: [f32; 4]) -> f32 {
        let half = (self.size.0 * 0.5, self.size.1 * 0.5);
        let q = (p.0 - half.0, p.1 - half.1);
        let cut = match (q.0 > 0.0, q.1 > 0.0) {
            (false, false) => cuts[0],
            (true, false) => cuts[1],
            (true, true) => cuts[2],
            (false, true) => cuts[3],
        };
        let o = (q.0.abs() - half.0, q.1.abs() - half.1);
        let square = o.0.max(0.0).hypot(o.1.max(0.0)) + o.0.max(o.1).min(0.0);
        square.max((o.0 + o.1 + cut) * std::f32::consts::FRAC_1_SQRT_2)
    }

    fn plate(&self, p: Point, cuts: [f32; 4]) -> Pixel {
        let d = self.plate_edge(p, cuts);
        let mut out = CLEAR;
        if self.shape.raised {
            let low = self.plate_edge((p.0, p.1 - 2.0), cuts);
            let k = (1.0 - low.max(0.0) / 10.0).clamp(0.0, 1.0);
            out[3] = k * k * 0.5 * (1.0 - inside(d));
        }
        out = over(out, faded(self.off, inside(d)));
        let from_line = (d + self.width * 0.5).abs() - self.width * 0.5;
        let near = glow_at(from_line, self.reach) * if d < 0.0 { 0.5 } else { 1.0 };
        over(out, faded(self.on, inside(from_line).max(near)))
    }

    fn arc(&self, p: Point, (start, whole): (f32, f32), filled: f32) -> Pixel {
        let half = self.size.0.min(self.size.1) * 0.5;
        let q = (p.0 - self.size.0 * 0.5, p.1 - self.size.1 * 0.5);
        let r = half - self.width * 0.5;
        let from_ring = (q.0.hypot(q.1) - r).abs() - self.width * 0.5;
        let turn = (q.0.atan2(-q.1) / TAU - start).rem_euclid(1.0);
        let along = turn / whole.max(1e-4);
        let past = if turn <= whole || whole >= 1.0 {
            f32::MIN
        } else {
            (turn - whole).min(1.0 - turn) * TAU * r
        };
        let mut d = from_ring.max(past);
        if self.n > 0.0 {
            let piece = (along * self.n).fract();
            let to_gap = piece.min(1.0 - piece) / self.n * whole * TAU * r;
            d = d.max(1.25 - to_gap);
        }
        if along <= filled && turn <= whole {
            shine(self.on, d, self.reach)
        } else {
            faded(self.off, inside(d))
        }
    }

    fn line(&self, p: Point, from: Point, to: Point) -> Pixel {
        let along = (to.0 - from.0, to.1 - from.1);
        let q = (p.0 - from.0 - 0.5, p.1 - from.1 - 0.5);
        let long = (along.0 * along.0 + along.1 * along.1).max(1e-4);
        let k = ((q.0 * along.0 + q.1 * along.1) / long).clamp(0.0, 1.0);
        let d = (q.0 - along.0 * k).hypot(q.1 - along.1 * k) - self.width * 0.5;
        shine(self.on, d, self.reach)
    }

    fn meter(&self, p: Point, filled: f32, slant: f32) -> Pixel {
        let n = self.n.max(1.0);
        let x = p.0 - slant * (0.5 - p.1 / self.size.1.max(1.0));
        let each = (self.size.0 + 3.0) / n;
        let i = (x / each).floor().clamp(0.0, n - 1.0);
        let half = (each - 3.0) * 0.5;
        let dx = (x - i * each - half).abs() - half;
        let d = dx.max((p.1 - self.size.1 * 0.5).abs() - self.size.1 * 0.5);
        let on = if n <= 1.0 {
            x < filled * self.size.0
        } else {
            (i + 0.5) / n < filled
        };
        if on {
            shine(self.on, d, self.reach)
        } else {
            faded(self.off, inside(d))
        }
    }

    fn crosses(&self, p: Point, step: f32) -> Pixel {
        let away = |v: f32| (v - (v / step).round() * step).abs();
        let o = (away(p.0 - self.size.0 * 0.5), away(p.1 - self.size.1 * 0.5));
        let on = (o.0 < 0.6 && o.1 < 2.6) || (o.1 < 0.6 && o.0 < 2.6);
        faded(self.on, if on { self.boxed(p) } else { 0.0 })
    }

    fn sweep(&self, p: Point) -> Pixel {
        let half = self.size.0.min(self.size.1) * 0.5;
        let q = (p.0 - self.size.0 * 0.5, p.1 - self.size.1 * 0.5);
        let r = q.0.hypot(q.1);
        let behind = (-q.0.atan2(-q.1) / TAU).rem_euclid(1.0);
        let trail = (1.0 - behind / 0.22).clamp(0.0, 1.0);
        let hand = (1.4 - behind * TAU * r).clamp(0.0, 1.0);
        let k = (trail * trail * 0.3 + hand * 0.8) * inside(r - half);
        faded(self.on, k)
    }

    fn lock(&self, p: Point) -> Pixel {
        let half = self.size.0.min(self.size.1) * 0.5;
        let q = (p.0 - self.size.0 * 0.5, p.1 - self.size.1 * 0.5);
        let r = q.0.hypot(q.1);
        let line = (half * 0.085).max(1.5);
        let breath = 0.82;
        let white = |v: f32| v + (1.0 - v) * 0.85;
        let hot = [white(self.on[0]), white(self.on[1]), white(self.on[2]), 1.0];
        let on = [self.on[0], self.on[1], self.on[2], 1.0];
        // One stroke laid over what is there, with its glow.
        let stroke = |under: Pixel, color: Pixel, d: f32, k: f32| {
            let far = (1.0 - d.max(0.0) / (half * 0.2)).clamp(0.0, 1.0);
            over(under, faded(color, inside(d).max(far * far * 0.4) * k))
        };
        let back = ((half * 0.72 - r) / (half * 0.18)).clamp(0.0, 1.0);
        let mut out = faded(self.off, back);
        // Of the two rings going out, the one that is half way.
        let ring = (r - half * (0.62 + 0.35 * 0.5)).abs() - 0.5;
        out = over(out, faded(on, inside(ring) * 0.5 * 0.75));
        let turn = q.0.atan2(-q.1) / TAU;
        let away = |n: f32, solid: f32, at: f32| {
            (((turn * n).rem_euclid(1.0) - 0.5).abs() - solid) / n * TAU * half * at
        };
        let broken = ((r - half * 0.62).abs() - line * 0.5).max(away(3.0, 0.29, 0.62));
        out = stroke(out, on, broken, breath);
        let large = ((half - 14.0) / 8.0).clamp(0.0, 1.0);
        let fine = ((r - half * 0.48).abs() - line * 0.3).max(away(12.0, 0.12, 0.48));
        out = over(out, faded(on, inside(fine) * 0.5 * large));
        let m = (q.0.abs() + q.1.abs()) * std::f32::consts::FRAC_1_SQRT_2;
        out = stroke(out, on, (m - half * 0.27).abs() - line * 0.5, 1.0);
        stroke(out, hot, m - half * 0.12, breath)
    }

    fn cone(&self, q: Point, far: f32, turn: f32) -> Pixel {
        // `width` is in quarters of a pixel, and here of a degree.
        let half = self.width * 4.0 / 720.0 * TAU;
        let r = q.0.hypot(q.1);
        let off = (q.0.atan2(-q.1) / TAU - turn + 0.5).rem_euclid(1.0) - 0.5;
        let past = off.abs() * TAU - half;
        // Out from its sides, and from its far end.
        let side = if past.abs() < 1.5 {
            past.sin() * r
        } else {
            past.signum() * r
        };
        let d = side.max(r - far);
        let fill = faded(self.off, inside(d) * (1.0 - 0.75 * (r / far).min(1.0)));
        over(fill, faded(self.on, inside(d.abs() - 0.75)))
    }

    fn orbit(&self, q: Point, far: f32, wide: f32) -> Pixel {
        let off = q.0.hypot(q.1) - far;
        if self.n < 0.5 {
            return faded(self.on, inside(off.abs() - self.width * 0.5));
        }
        let turn = q.1.atan2(q.0) / TAU + 0.5;
        let pieces = (far * TAU / 5.0).floor().max(12.0);
        let at = ((turn * pieces).floor(), (off / 5.0).floor());
        let fract = |v: f32| v - v.floor();
        let mid = (
            (fract(turn * pieces) - 0.5) * 5.0,
            (fract(off / 5.0) - 0.5) * 5.0,
        );
        let k = speck(at, 1.0);
        let thin = (1.0 - off.abs() / (wide.max(3.0) * 0.5)).clamp(0.0, 1.0);
        let rock = match k < 0.62 * thin {
            true => inside(mid.0.hypot(mid.1) - 0.5 - k * 1.3),
            false => 0.0,
        };
        faded(self.on, rock * (0.45 + 0.55 * speck(at, 2.0)) + thin * 0.10)
    }

    fn orb(&self, q: Point, far: f32, angle: f32) -> Pixel {
        let seed = self.width * 4.0 * 0.37;
        let look = self.n as u8;
        let r = q.0.hypot(q.1);
        let k = (q.0 / far, q.1 / far);
        let mix = |a: Pixel, b: Pixel, t: f32| {
            let of = |i: usize| a[i] + (b[i] - a[i]) * t;
            [of(0), of(1), of(2), 1.0]
        };
        if look == 0 {
            let glow = (1.0 - (r - far) / (far * 1.5)).clamp(0.0, 1.0);
            let halo = [self.off[0], self.off[1], self.off[2], glow.powi(3) * 0.6];
            let white = [1.0, 0.98, 0.9, 1.0];
            let core = mix(white, self.on, smooth(0.2, 1.0, r / far));
            return over(halo, faded(core, inside(r - far)));
        }
        let z = (1.0 - k.0 * k.0 - k.1 * k.1).max(0.0).sqrt();
        let light = (angle.sin() * 0.88, -angle.cos() * 0.88, 0.47);
        let lit = k.0 * light.0 + k.1 * light.1 + z * light.2;
        let lit = (lit * 1.35 + 0.1).clamp(0.0, 1.0);
        let near = 2.2 / (0.45 + 0.55 * z);
        let ground = (k.0 * near + seed, k.1 * near + seed);
        let mixed = match look {
            2 | 3 => {
                let warp = (cloud((ground.0 * 1.6, ground.1 * 1.6), seed) - 0.5) * 0.16;
                let lean = k.1 + k.0 * 0.22 + warp;
                smooth(0.3, 0.7, clouds((3.0, lean * 6.0 + seed), seed))
            }
            4 => clouds((ground.0 * 1.7, ground.1 * 1.7), seed) * 0.8,
            _ => smooth(0.42, 0.58, clouds(ground, seed)),
        };
        let base = mix(self.on, self.off, mixed);
        let rim = (1.0 - z) * lit * if look == 4 { 0.12 } else { 0.5 };
        let sky = mix(self.off, [0.7, 0.85, 1.0, 1.0], 0.6);
        let seen = |i: usize| base[i] * (0.07 + 0.93 * lit) + sky[i] * rim * 0.5;
        let out = [seen(0), seen(1), seen(2), inside(r - far)];
        if look != 3 {
            return out;
        }
        let flat = (k.0 * 0.97 - k.1 * 0.22, (k.1 * 0.97 + k.0 * 0.22) * 3.4);
        let at = flat.0.hypot(flat.1);
        let band = smooth(1.35, 1.42, at) * (1.0 - smooth(2.1, 2.2, at));
        let gap = 0.55 + 0.45 * cloud((at * 14.0, 1.0), seed);
        let ring = mix(self.off, [0.9, 0.86, 0.78, 1.0], 0.4);
        let ring = faded(ring, band * gap * 0.8);
        match flat.1 > 0.0 {
            true => over(out, ring),
            false => over(ring, out),
        }
    }

    fn pulse(&self, p: Point, rate: f32) -> Pixel {
        let each = 3600.0 / rate.max(1.0);
        let high = if rate > 0.0 { self.size.1 * 0.55 } else { 0.0 };
        let y = |x: f32| self.size.1 * 0.62 - beat((x / each).rem_euclid(1.0)) * high;
        let (here, steep) = (y(p.0), y(p.0 + 1.0) - y(p.0));
        let d = (p.1 - here).abs() / (1.0 + steep * steep).sqrt() - self.width * 0.5;
        let age = 0.15 + 0.85 * (p.0 / self.size.0.max(1.0)).clamp(0.0, 1.0);
        faded(shine(self.on, d, self.reach), age * self.boxed(p))
    }
}

fn smooth(from: f32, to: f32, v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A number of 0 to 1 for each whole place, the same every time.
fn speck(at: Point, seed: f32) -> f32 {
    let v = (at.0 * 12.9898 + at.1 * 78.233 + seed * 3.17).sin() * 437.585;
    v - v.floor()
}

/// Those run together between the places.
fn cloud(at: Point, seed: f32) -> f32 {
    let i = (at.0.floor(), at.1.floor());
    let ease = |f: f32| f * f * (3.0 - 2.0 * f);
    let k = (ease(at.0 - i.0), ease(at.1 - i.1));
    let row = |y: f32| {
        let (a, b) = (speck((i.0, y), seed), speck((i.0 + 1.0, y), seed));
        a + (b - a) * k.0
    };
    let (top, low) = (row(i.1), row(i.1 + 1.0));
    top + (low - top) * k.1
}

fn clouds(at: Point, seed: f32) -> f32 {
    let of = |by: f32, on: f32| cloud((at.0 * by + on, at.1 * by + on), seed);
    of(1.0, 0.0) * 0.55 + of(2.3, 7.0) * 0.3 + of(5.1, 3.0) * 0.15
}

/// How high a heartbeat stands `t` of the way through it.
fn beat(t: f32) -> f32 {
    let bump = |at: f32, narrow: f32| (-((t - at) * narrow).powi(2)).exp();
    0.16 * bump(0.2, 22.0) + bump(0.36, 60.0) - 0.34 * bump(0.41, 60.0) + 0.24 * bump(0.62, 14.0)
}

/// Draw `shape`, pixel by pixel; a plate's middle, all one colour across,
/// a row at a time.
pub(super) fn draw_shape<C: Canvas + ?Sized>(shape: &Shape, fb: &mut C) {
    if shape.kind == Kind::Boot || shape.rect.w == 0 || shape.rect.h == 0 {
        return;
    }
    let drawn = Drawn::of(shape);
    let r = shape.rect;
    let spill = shape.spill();
    let all = Rect::new(
        r.x - spill,
        r.y - spill,
        r.w as i32 + 2 * spill,
        r.h as i32 + 2 * spill,
    );
    let middle = plain_middle(shape);
    let (w, h) = (fb.canvas_width() as i32, fb.canvas_height() as i32);
    for y in all.y.max(0)..all.bottom().min(h) {
        let row = middle.filter(|m| y >= m.y && y < m.bottom());
        let mut x = all.x.max(0);
        while x < all.right().min(w) {
            let p = ((x - r.x) as f32 + 0.5, (y - r.y) as f32 + 0.5);
            if let Some(m) = row.filter(|m| x == m.x.max(0) && x < m.right()) {
                let w = (m.right() - x) as u32;
                fb.blend_rect(x, y, w, 1, color(drawn.off));
                x = m.right();
                continue;
            }
            let c = color(drawn.at(p));
            if c.a > 0 {
                fb.blend_rect(x, y, 1, 1, c);
            }
            x += 1;
        }
    }
}

/// The part of a plate that is only fill.
fn plain_middle(shape: &Shape) -> Option<Rect> {
    let Kind::Plate { cuts } = shape.kind else {
        return None;
    };
    let edge = i32::from(shape.glow) + i32::from(shape.width) / 4 + 2;
    let cut = i32::from(cuts.into_iter().max().unwrap_or(0));
    let m = shape.rect.inset(edge.max(cut), edge.max(cut));
    (m.w > 0 && m.h > 0).then_some(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ON: Rgba = (255, 0, 0, 255);
    const OFF: Rgba = (0, 0, 255, 255);

    fn at(shape: Shape, x: i32, y: i32) -> [u8; 4] {
        let p = (
            (x - shape.rect.x) as f32 + 0.5,
            (y - shape.rect.y) as f32 + 0.5,
        );
        let c = color(Drawn::of(&shape).at(p));
        [c.r, c.g, c.b, c.a]
    }

    #[test]
    fn a_plate_has_its_corners_cut_and_a_line_round_it() {
        let plate = Shape::plate(Rect::new(10, 10, 40, 30), [12, 0, 0, 0], ON, OFF);
        assert_eq!(at(plate, 11, 11)[3], 0, "cut away");
        assert_eq!(at(plate, 49, 39), [255, 0, 0, 255], "not this one");
        assert_eq!(at(plate, 30, 10), [255, 0, 0, 255], "its line");
        assert_eq!(at(plate, 30, 20)[2..], [255, 255], "its fill");
        assert_eq!(at(plate, 30, 8)[3], 0);
        assert!(at(plate.glow(8), 30, 8)[3] > 0, "it glows past its box");
    }

    #[test]
    fn a_dial_is_lit_as_far_as_it_is_filled() {
        let r = Rect::new(0, 0, 41, 41);
        let dial = Shape::arc(r, (-90, 180), 500, ON, OFF).width(16);
        assert_eq!(at(dial, 6, 8), [255, 0, 0, 255], "the first half");
        assert_eq!(at(dial, 34, 8), [0, 0, 255, 255], "the second");
        assert_eq!(at(dial, 20, 39)[3], 0, "the part it leaves out");
        assert_eq!(at(dial, 20, 20)[3], 0, "its middle");
    }

    #[test]
    fn a_bar_lights_whole_pieces() {
        let bar = Shape::meter(Rect::new(0, 0, 97, 8), 5, 400, ON, OFF);
        let lit = [5, 25, 45, 65, 85].map(|x| at(bar, x, 4)[0] == 255);
        assert_eq!(lit, [true, true, false, false, false]);
        assert_eq!(at(bar, 18, 4)[3], 0, "a gap");
    }

    #[test]
    fn a_body_is_light_on_the_side_of_its_sun() {
        use crate::render::ui::shape::Orb;
        let plot = Rect::new(0, 0, 200, 200);
        let grey = (200, 200, 200, 255);
        let orb = |light| Shape::orb(plot, ((100, 100), 40), Orb::Moon, light, (grey, grey, 3));
        let bright = |light, x, y| i32::from(at(orb(light), x, y)[0]);
        assert!(bright(0, 100, 70) > bright(0, 100, 130) + 60, "from above");
        assert!(
            bright(90, 130, 100) > bright(90, 70, 100) + 60,
            "from the right"
        );
        assert_eq!(at(orb(0), 100, 145)[3], 0, "no more than it is large");
    }

    #[test]
    fn a_cone_is_filled_the_way_it_points() {
        let plot = Rect::new(0, 0, 200, 200);
        let looks = (ON, (200, 200, 200, 200));
        let cone = |angle| Shape::cone(plot, ((100, 100), 80), (angle, 40), looks);
        assert!(at(cone(0), 100, 60)[3] > 60, "up");
        assert_eq!(at(cone(0), 100, 140)[3], 0);
        assert_eq!(at(cone(0), 100, 15)[3], 0, "past its end");
        assert!(at(cone(16384), 140, 100)[3] > 60, "a quarter turn is right");
        assert_eq!(at(cone(16384), 100, 60)[3], 0);
    }

    #[test]
    fn a_way_round_the_sun_shows_where_it_crosses_the_box() {
        let plot = Rect::new(0, 0, 200, 100);
        let way = Shape::orbit(plot, (100, 5050), 5000, ON);
        assert!(at(way, 100, 50)[3] > 100);
        assert_eq!(at(way, 100, 60)[3], 0);
    }

    #[test]
    fn the_middle_drawn_by_rows_is_the_same() {
        use crate::render::graphics::framebuffer::FrameBuffer;
        let shape = Shape::plate(Rect::new(4, 4, 50, 40), [9, 0, 9, 0], ON, OFF).glow(4);
        let mut fb = FrameBuffer::new(60, 50).unwrap();
        draw_shape(&shape, &mut fb);
        for (x, y) in [(30, 25), (15, 30), (20, 15)] {
            let c = fb.pixel(x, y).unwrap();
            assert_eq!([c.r, c.g, c.b, 255], at(shape, x as i32, y as i32));
        }
    }
}
