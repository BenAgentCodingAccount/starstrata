//! [`Rect`]: a box in framebuffer pixels, which every window lays its
//! parts out in, draws them in and hit-tests them with.

/// A rectangle in framebuffer pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rect {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Width.
    pub w: u32,
    /// Height.
    pub h: u32,
}

impl Rect {
    /// The box at `(x, y)`, `w` by `h` (nothing if negative).
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self {
            x,
            y,
            w: w.max(0) as u32,
            h: h.max(0) as u32,
        }
    }

    /// Whether pixel `(px, py)` is inside.
    pub fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.right() && py >= self.y && py < self.bottom()
    }

    /// Right edge (exclusive).
    pub fn right(&self) -> i32 {
        self.x + self.w as i32
    }

    /// Bottom edge (exclusive).
    pub fn bottom(&self) -> i32 {
        self.y + self.h as i32
    }

    /// The box `dx` in from each side and `dy` from top and bottom.
    pub fn inset(&self, dx: i32, dy: i32) -> Self {
        let (w, h) = (self.w as i32 - 2 * dx, self.h as i32 - 2 * dy);
        Self::new(self.x + dx, self.y + dy, w, h)
    }

    /// Its middle.
    pub fn centre(&self) -> (i32, i32) {
        (self.x + self.w as i32 / 2, self.y + self.h as i32 / 2)
    }
}
