//! [`Dab`]: a rectangle drawn in the world that is no thing in it: plain (a
//! shot's bolt, a spark) or a picture (a bullet hole, blood).

use super::{Color, SpriteId};

/// A rectangle in tile space. Lengths are in 1/65536 tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dab {
    /// Its middle.
    pub at: (i64, i64),
    /// Its length (along `angle`) and width.
    pub size: (i64, i64),
    /// Which way it points, a binary angle (0 is east, clockwise).
    pub angle: u16,
    /// The picture on it; `None` for plain colour.
    pub picture: Option<SpriteId>,
    /// Its colour, with its opacity; a picture's colours are multiplied by
    /// it.
    pub color: Color,
    /// Whether it shines: drawn bright in the dark, and blooms (a
    /// picture is only bright).
    pub glow: bool,
}
