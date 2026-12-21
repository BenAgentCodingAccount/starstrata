//! Where the gases may still be uneven: the part of a level the mixing
//! pass must look at.

/// A rectangle of tiles, `x0..=x1` by `y0..=y1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MixArea {
    pub x0: u16,
    pub y0: u16,
    pub x1: u16,
    pub y1: u16,
}

impl MixArea {
    /// Just tile (x, y).
    pub fn tile(x: u16, y: u16) -> Self {
        Self {
            x0: x,
            y0: y,
            x1: x,
            y1: y,
        }
    }

    /// Every tile of a `width` × `height` level (at least one tile).
    pub fn all(width: u16, height: u16) -> Self {
        Self {
            x0: 0,
            y0: 0,
            x1: width.saturating_sub(1),
            y1: height.saturating_sub(1),
        }
    }

    /// The smallest rectangle holding this one and tile (x, y).
    pub fn grow(self, x: u16, y: u16) -> Self {
        Self {
            x0: self.x0.min(x),
            y0: self.y0.min(y),
            x1: self.x1.max(x),
            y1: self.y1.max(y),
        }
    }

    /// This rectangle one tile bigger on every side, inside a `width` ×
    /// `height` level.
    pub fn widened(self, width: u16, height: u16) -> Self {
        Self {
            x0: self.x0.saturating_sub(1),
            y0: self.y0.saturating_sub(1),
            x1: (self.x1 + 1).min(width.saturating_sub(1)),
            y1: (self.y1 + 1).min(height.saturating_sub(1)),
        }
    }
}
