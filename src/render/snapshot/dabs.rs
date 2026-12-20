//! [`Dab`]: a small plain rectangle drawn in the world, for what has no
//! picture: a shot's bolt, sparks, a drop of blood, a bullet hole.

use super::Color;

/// A solid rectangle in tile space. Lengths are in 1/65536 tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dab {
    /// Its middle.
    pub at: (i64, i64),
    /// Its length (along `angle`) and width.
    pub size: (i64, i64),
    /// Which way it points, a binary angle (0 is east, clockwise).
    pub angle: u16,
    /// Its colour, with its opacity.
    pub color: Color,
    /// Whether it shines: drawn bright in the dark, and blooms.
    pub glow: bool,
}
