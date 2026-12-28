//! [`Shape`]: the glowing lines, plates and dials that consoles and windows
//! are made of. Each is one quad worked out pixel by pixel in the shader
//! (`shape.wgsl`), so its glow and its motion cost the CPU nothing: a shape
//! that moves is the same element in every frame, and the clock is the
//! GPU's. `graphics/shape_pixels.rs` works out the same for the CPU
//! renderer, standing still.
//!
//! Everything is in whole numbers, so elements can be compared to see
//! whether anything changed.

use super::theme::Rgba;
use super::Rect;

/// What a [`Shape`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A plate with its corners cut off: how many pixels, from the top left
    /// clockwise. `color` is its line, `second` its fill.
    Plate { cuts: [u8; 4] },
    /// Part of a ring that fills the box, clockwise from `start` degrees
    /// (0 is up) for `sweep` degrees. The first `filled` thousandths are in
    /// `color`, the rest in `second`. In `n` pieces, if not 0.
    Arc { start: i16, sweep: i16, filled: u16 },
    /// A line between two points of the box, in pixels from its corner.
    Line { from: (i16, i16), to: (i16, i16) },
    /// A bar in `n` slanted pieces, the first `filled` thousandths of it in
    /// `color` and the rest in `second`.
    Meter { filled: u16, slant: i8 },
    /// `color` at one side running into `second` at the other: down, or
    /// `across`.
    Fade { across: bool },
    /// Fine lines across, and a brighter band that drifts down.
    Scan,
    /// Small crosses every `step` pixels, from the middle outwards.
    Grid { step: u8 },
    /// A radar's hand going round, with its trail.
    Sweep,
    /// A heartbeat drawn across, `rate` beats a minute: 0 is a flat line.
    Pulse { rate: u16 },
    /// Covers the box and clears from the middle as a console comes on.
    Boot,
    /// The mark of what holds the ship's drive: a hot core in a hollow
    /// diamond, a broken ring turning round it and rings going out from it.
    /// `second` is the glass behind it.
    Lock,
    /// A circle `far` pixels round `middle` (from the box's corner), as much
    /// of it as is in the box: a planet's way round its sun may be far larger
    /// than the screen. `width` is its line; with `n` not 0, a belt of rocks
    /// that wide in whole pixels (`wide`).
    Orbit {
        middle: (i32, i32),
        far: i32,
        wide: u16,
    },
    /// A sun, a planet or a moon of `far` pixels round `middle`, as much of
    /// it as is in the box. Its ground is `color` and `second`, laid out by
    /// `width`; the light comes from `light` degrees (0 is up). Which it is,
    /// is `n`: [`Orb`].
    Orb {
        middle: (i32, i32),
        far: i32,
        light: i16,
    },
    /// A cone from `middle` out to `far` pixels, as much of it as is in the
    /// box: `width` degrees wide, its middle pointing `angle` (binary,
    /// clockwise from up). Filled with `second`, less the farther out, with
    /// a line of `color` round it.
    Cone {
        middle: (i32, i32),
        far: i32,
        angle: u16,
    },
}

/// What a [`Kind::Orb`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orb {
    Sun,
    /// Land and sea.
    Rock,
    /// Bands of cloud.
    Gas,
    /// Bands, and a ring round it.
    Ringed,
    /// Bare, with craters.
    Moon,
}

/// One shape, filling `rect`; its glow goes past it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shape {
    pub rect: Rect,
    pub kind: Kind,
    pub color: Rgba,
    pub second: Rgba,
    /// How far it glows, in pixels.
    pub glow: u8,
    /// How wide its line is, in quarters of a pixel.
    pub width: u8,
    /// How many pieces it is in.
    pub n: u8,
    /// Whether it throws a shadow, to stand out from what is under it.
    pub raised: bool,
    /// Whether it throbs, to be noticed.
    pub throbs: bool,
}

impl Shape {
    fn new(rect: Rect, kind: Kind, color: Rgba, second: Rgba) -> Self {
        Self {
            rect,
            kind,
            color,
            second,
            glow: 0,
            width: 4,
            n: 0,
            raised: false,
            throbs: false,
        }
    }

    /// A plate with its corners cut by `cuts` pixels.
    pub fn plate(rect: Rect, cuts: [u8; 4], line: Rgba, fill: Rgba) -> Self {
        Self::new(rect, Kind::Plate { cuts }, line, fill)
    }

    /// A gauge round `rect`: see [`Kind::Arc`].
    pub fn arc(rect: Rect, (start, sweep): (i16, i16), filled: u16, on: Rgba, off: Rgba) -> Self {
        let kind = Kind::Arc {
            start,
            sweep,
            filled: filled.min(1000),
        };
        Self::new(rect, kind, on, off)
    }

    /// A line from `from` to `to`, pixels of the screen.
    pub fn line(from: (i32, i32), to: (i32, i32), color: Rgba) -> Self {
        let (x, y) = (from.0.min(to.0), from.1.min(to.1));
        let (w, h) = ((from.0 - to.0).abs() + 1, (from.1 - to.1).abs() + 1);
        let at = |p: (i32, i32)| ((p.0 - x) as i16, (p.1 - y) as i16);
        let kind = Kind::Line {
            from: at(from),
            to: at(to),
        };
        Self::new(Rect::new(x, y, w, h), kind, color, color)
    }

    /// A bar in `n` pieces: see [`Kind::Meter`].
    pub fn meter(rect: Rect, n: u8, filled: u16, on: Rgba, off: Rgba) -> Self {
        let kind = Kind::Meter {
            filled: filled.min(1000),
            slant: 0,
        };
        Self {
            n,
            ..Self::new(rect, kind, on, off)
        }
    }

    /// `from` running into `to`, down the box or `across` it.
    pub fn fade(rect: Rect, across: bool, from: Rgba, to: Rgba) -> Self {
        Self::new(rect, Kind::Fade { across }, from, to)
    }

    /// Any other `kind`, in one colour.
    pub fn of(rect: Rect, kind: Kind, color: Rgba) -> Self {
        Self::new(rect, kind, color, color)
    }

    /// A circle, as much of it as is in `within`; see [`Kind::Orbit`].
    pub fn orbit(within: Rect, middle: (i32, i32), far: i32, color: Rgba) -> Self {
        let middle = (middle.0 - within.x, middle.1 - within.y);
        let kind = Kind::Orbit {
            middle,
            far,
            wide: 0,
        };
        Self::new(within, kind, color, color)
    }

    /// Rocks all along a circle, `wide` pixels across; see [`Kind::Orbit`].
    pub fn belt(within: Rect, middle: (i32, i32), far: i32, wide: u16, color: Rgba) -> Self {
        let middle = (middle.0 - within.x, middle.1 - within.y);
        let kind = Kind::Orbit { middle, far, wide };
        Self::new(within, kind, color, color).pieces(1)
    }

    /// A body, as much of it as is in `within`; see [`Kind::Orb`]. `looks`
    /// are its two colours and how they are laid out.
    pub fn orb(
        within: Rect,
        (middle, far): ((i32, i32), i32),
        orb: Orb,
        light: i16,
        (color, second, seed): (Rgba, Rgba, u8),
    ) -> Self {
        // Room for a corona, or a ring.
        let room = far * 5 / 2 + 2;
        let (x, y) = (
            (middle.0 - room).max(within.x),
            (middle.1 - room).max(within.y),
        );
        let right = (middle.0 + room).min(within.right());
        let low = (middle.1 + room).min(within.bottom());
        let rect = Rect::new(x, y, (right - x).max(0), (low - y).max(0));
        let kind = Kind::Orb {
            middle: (middle.0 - x, middle.1 - y),
            far,
            light,
        };
        Self::new(rect, kind, color, second)
            .width(seed)
            .pieces(orb as u8)
    }

    /// A cone, as much of it as is in `within`; see [`Kind::Cone`].
    pub fn cone(
        within: Rect,
        (middle, far): ((i32, i32), i32),
        (angle, wide): (u16, u8),
        (line, fill): (Rgba, Rgba),
    ) -> Self {
        let middle = (middle.0 - within.x, middle.1 - within.y);
        let kind = Kind::Cone { middle, far, angle };
        Self::new(within, kind, line, fill).width(wide)
    }

    pub fn glow(self, glow: u8) -> Self {
        Self { glow, ..self }
    }

    /// Its line `quarters` of a pixel wide.
    pub fn width(self, quarters: u8) -> Self {
        Self {
            width: quarters,
            ..self
        }
    }

    pub fn pieces(self, n: u8) -> Self {
        Self { n, ..self }
    }

    pub fn raised(self) -> Self {
        Self {
            raised: true,
            ..self
        }
    }

    pub fn throbs(self, throbs: bool) -> Self {
        Self { throbs, ..self }
    }

    /// Whether it moves with nothing changing it.
    pub fn moves(&self) -> bool {
        let moving = matches!(
            self.kind,
            Kind::Scan | Kind::Sweep | Kind::Pulse { .. } | Kind::Boot | Kind::Lock
        );
        self.throbs || moving
    }

    /// How far it is drawn past its box, in pixels.
    pub fn spill(&self) -> i32 {
        i32::from(self.glow).max(if self.raised { 10 } else { 0 }) + 1
    }

    /// Its numbers as the shader takes them: four that depend on what it
    /// is, and a word with the rest.
    pub fn packed(&self) -> ([f32; 4], u32) {
        let (kind, p) = match self.kind {
            Kind::Plate { cuts } => (0, cuts.map(f32::from)),
            Kind::Arc {
                start,
                sweep,
                filled,
            } => (
                1,
                [start.into(), sweep.into(), f32::from(filled) / 1000.0, 0.0],
            ),
            Kind::Line { from, to } => (2, [from.0, from.1, to.0, to.1].map(f32::from)),
            Kind::Meter { filled, slant } => {
                (3, [f32::from(filled) / 1000.0, slant.into(), 0.0, 0.0])
            }
            Kind::Fade { across } => (4, [f32::from(u8::from(across)), 0.0, 0.0, 0.0]),
            Kind::Scan => (5, [0.0; 4]),
            Kind::Grid { step } => (6, [step.into(), 0.0, 0.0, 0.0]),
            Kind::Sweep => (7, [0.0; 4]),
            Kind::Pulse { rate } => (8, [rate.into(), 0.0, 0.0, 0.0]),
            Kind::Boot => (9, [0.0; 4]),
            Kind::Lock => (10, [0.0; 4]),
            Kind::Orbit { middle, far, wide } => (
                11,
                [middle.0 as f32, middle.1 as f32, far as f32, wide.into()],
            ),
            Kind::Orb { middle, far, light } => (
                12,
                [middle.0 as f32, middle.1 as f32, far as f32, light.into()],
            ),
            Kind::Cone { middle, far, angle } => (
                13,
                [
                    middle.0 as f32,
                    middle.1 as f32,
                    far as f32,
                    f32::from(angle) / 65536.0,
                ],
            ),
        };
        let word = kind
            | u32::from(self.raised) << 4
            | u32::from(self.throbs) << 5
            | u32::from(self.glow) << 8
            | u32::from(self.width) << 16
            | u32::from(self.n) << 24;
        (p, word)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgba = (255, 0, 0, 255);

    #[test]
    fn a_line_is_boxed_by_its_ends() {
        let line = Shape::line((10, 30), (4, 20), RED);
        assert_eq!(line.rect, Rect::new(4, 20, 7, 11));
        let ends = Kind::Line {
            from: (6, 10),
            to: (0, 0),
        };
        assert_eq!(line.kind, ends);
    }

    #[test]
    fn a_body_is_boxed_as_far_as_it_shows() {
        let plot = Rect::new(100, 100, 400, 300);
        let looks = (RED, RED, 9);
        let orb = Shape::orb(plot, ((110, 200), 20), Orb::Rock, 0, looks);
        assert_eq!((orb.rect.x, orb.rect.y), (100, 148));
        assert_eq!(orb.packed().0[..3], [10.0, 52.0, 20.0]);
        let gone = Shape::orb(plot, ((-900, 200), 20), Orb::Rock, 0, looks);
        assert_eq!(gone.rect.w, 0);
    }

    #[test]
    fn its_numbers_are_packed_apart() {
        let shape = Shape::meter(Rect::new(0, 0, 9, 9), 5, 2000, RED, RED);
        let (p, word) = shape.glow(7).width(6).throbs(true).packed();
        assert_eq!(p[0], 1.0, "never over full");
        assert_eq!(word, 3 | 1 << 5 | 7 << 8 | 6 << 16 | 5 << 24);
    }

    #[test]
    fn only_what_moves_by_itself_says_so() {
        let r = Rect::new(0, 0, 9, 9);
        assert!(!Shape::plate(r, [0; 4], RED, RED).moves());
        assert!(Shape::plate(r, [0; 4], RED, RED).throbs(true).moves());
        assert!(Shape::of(r, Kind::Sweep, RED).moves());
        assert!(Shape::of(r, Kind::Lock, RED).moves());
    }
}
