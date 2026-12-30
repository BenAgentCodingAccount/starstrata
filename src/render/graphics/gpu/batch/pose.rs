//! [`Pose`]: where a grid's tile space sits in the frame being drawn.

use crate::game::grid::{GridTransform, TRANSFORM_UNITS_PER_TILE};
use crate::game::trig::{cos_q30, sin_q30, ONE_Q30};

/// Where a grid's tile space sits in the frame being drawn (the tile space
/// of the grid the player is on): turned by an angle, then moved.
///
/// `apply` maps a point of the grid to the frame:
/// `(cos * x - sin * y + dx, sin * x + cos * y + dy)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    /// Cosine of the angle.
    pub cos: f32,
    /// Sine of the angle (clockwise, y down).
    pub sin: f32,
    /// Move in x, in tiles.
    pub dx: f32,
    /// Move in y, in tiles.
    pub dy: f32,
}

impl Pose {
    /// No turn, no move.
    pub const IDENTITY: Pose = Pose {
        cos: 1.0,
        sin: 0.0,
        dx: 0.0,
        dy: 0.0,
    };

    /// The pose of a fixed-point grid transform, for drawing. Exact quarter
    /// turns stay exact.
    pub fn from_transform(t: &GridTransform) -> Self {
        let one = ONE_Q30 as f32;
        let unit = TRANSFORM_UNITS_PER_TILE as f64;
        Pose {
            cos: cos_q30(t.angle) as f32 / one,
            sin: sin_q30(t.angle) as f32 / one,
            dx: (t.x as f64 / unit) as f32,
            dy: (t.y as f64 / unit) as f32,
        }
    }

    /// A turn by binary angle `angle` (clockwise), with no move.
    pub fn turn(angle: u16) -> Self {
        Pose::from_transform(&GridTransform {
            angle,
            ..GridTransform::IDENTITY
        })
    }

    /// Whether the pose turns nothing (moves aside).
    pub fn is_unturned(&self) -> bool {
        self.sin == 0.0 && self.cos == 1.0
    }

    /// This pose with everything on the grid drawn `size` times as large,
    /// its tile (0, 0)'s corner staying put. Only for drawing: such a pose
    /// can't be [`Self::unapply`]'d.
    pub fn shrunk(self, size: f32) -> Pose {
        Pose {
            cos: self.cos * size,
            sin: self.sin * size,
            ..self
        }
    }

    /// Map a point of the grid into the frame.
    pub fn apply(&self, x: f32, y: f32) -> (f32, f32) {
        (
            self.cos * x - self.sin * y + self.dx,
            self.sin * x + self.cos * y + self.dy,
        )
    }

    /// Map a point of the frame into the grid (the inverse of [`Self::apply`]).
    pub fn unapply(&self, x: f32, y: f32) -> (f32, f32) {
        let (x, y) = (x - self.dx, y - self.dy);
        (self.cos * x + self.sin * y, -self.sin * x + self.cos * y)
    }

    /// This pose, but turned to `up`'s angle about grid point `(cx, cy)`,
    /// which stays where this pose puts it. A tile of a grid docked a
    /// quarter turn round is drawn this way about its centre, so its image
    /// stands upright along its dock tree's up.
    pub fn upright_about(&self, up: Pose, cx: f32, cy: f32) -> Pose {
        let (ax, ay) = self.apply(cx, cy);
        let (rx, ry) = (up.cos * cx - up.sin * cy, up.sin * cx + up.cos * cy);
        Pose {
            cos: up.cos,
            sin: up.sin,
            dx: ax - rx,
            dy: ay - ry,
        }
    }

    /// The turn of this pose, without its place, `quarters` quarter turns
    /// clockwise further round.
    pub fn quarter_turned(&self, quarters: u8) -> Pose {
        let (mut cos, mut sin) = (self.cos, self.sin);
        for _ in 0..quarters % 4 {
            (cos, sin) = (-sin, cos);
        }
        Pose {
            cos,
            sin,
            dx: 0.0,
            dy: 0.0,
        }
    }

    /// Quarter turns (clockwise, 0 to 3) from a grid at this pose to `up`:
    /// a direction `d` on the grid points `d.turned(turns)` along `up`.
    pub fn turns_to(&self, up: Pose) -> u8 {
        (self.quarter_turns() + 4 - up.quarter_turns()) % 4
    }

    /// The pose's turn rounded to whole quarter turns clockwise (0 to 3):
    /// the turn of the grid's "up" as seen in the frame.
    pub fn quarter_turns(&self) -> u8 {
        let quarters = self.sin.atan2(self.cos) / std::f32::consts::FRAC_PI_2;
        quarters.round().rem_euclid(4.0) as u8 % 4
    }
}
