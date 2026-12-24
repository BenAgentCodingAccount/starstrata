//! [`PerTile`]: something kept for each tile of a map that a search comes
//! to, found by its place alone.

/// Tiles along a block's side, as a power of two.
const SIDE_BITS: u32 = 4;
const SIDE: usize = 1 << SIDE_BITS;

/// A `T` for every tile of a map, made in square blocks as tiles in them are
/// first asked for: a short search on a big map touches few.
pub(super) struct PerTile<T> {
    /// Blocks along the map's width.
    across: usize,
    /// Which block of `kept` each is, from 1; 0 for one not made yet.
    blocks: Vec<u32>,
    kept: Vec<T>,
}

impl<T: Clone + Default> PerTile<T> {
    pub fn new(width: u16, height: u16) -> Self {
        let across = usize::from(width).div_ceil(SIDE);
        Self {
            across,
            blocks: vec![0; across * usize::from(height).div_ceil(SIDE)],
            kept: Vec::new(),
        }
    }

    /// What is kept for tile `(x, y)`, which must be on the map; the default
    /// until it is changed.
    pub fn at(&mut self, x: u16, y: u16) -> &mut T {
        let (x, y) = (usize::from(x), usize::from(y));
        let block = &mut self.blocks[(y >> SIDE_BITS) * self.across + (x >> SIDE_BITS)];
        if *block == 0 {
            self.kept
                .resize(self.kept.len() + SIDE * SIDE, T::default());
            *block = (self.kept.len() / (SIDE * SIDE)) as u32;
        }
        let first = (*block as usize - 1) * SIDE * SIDE;
        &mut self.kept[first + (y % SIDE) * SIDE + x % SIDE]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tile_keeps_its_own() {
        let (w, h) = (37, 21);
        let mut kept: PerTile<u32> = PerTile::new(w, h);
        let tiles = || (0..h).flat_map(|y| (0..w).map(move |x| (x, y)));
        let number = |x: u16, y: u16| u32::from(y) * 100 + u32::from(x) + 1;
        for (x, y) in tiles() {
            assert_eq!(*kept.at(x, y), 0);
            *kept.at(x, y) = number(x, y);
        }
        assert!(tiles().all(|(x, y)| *kept.at(x, y) == number(x, y)));
    }
}
