//! A set of a map's tiles, asked of on every step of every way somebody
//! looks for ([`crate::game::level::Level::blocked_by_object`]): a bit a
//! tile, so asking takes as long with one tile in it as with thousands.

/// Tiles by `(x, y)`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TileSet {
    width: u16,
    bits: Vec<u64>,
    any: bool,
}

impl TileSet {
    /// `tiles` of a map `width` by `height`; those off it are left out.
    pub fn of((width, height): (u16, u16), tiles: impl IntoIterator<Item = (u16, u16)>) -> Self {
        let mut set = Self::default();
        for (x, y) in tiles {
            if x >= width || y >= height {
                continue;
            }
            if !set.any {
                let all = usize::from(width) * usize::from(height);
                set = Self {
                    width,
                    bits: vec![0; all.div_ceil(64)],
                    any: true,
                };
            }
            let i = set.index(x, y);
            set.bits[i / 64] |= 1 << (i % 64);
        }
        set
    }

    fn index(&self, x: u16, y: u16) -> usize {
        usize::from(y) * usize::from(self.width) + usize::from(x)
    }

    /// Whether `(x, y)` is one of them.
    #[inline]
    pub fn contains(&self, x: u16, y: u16) -> bool {
        let i = self.index(x, y);
        x < self.width
            && self
                .bits
                .get(i / 64)
                .is_some_and(|b| b >> (i % 64) & 1 == 1)
    }

    /// Whether there is none.
    pub fn is_empty(&self) -> bool {
        !self.any
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_has_what_was_put_in_and_nothing_off_the_map() {
        let set = TileSet::of((70, 5), [(69, 0), (0, 1), (3, 4), (70, 1), (3, 5)]);
        let every = |x, y| set.contains(x, y);
        let found: Vec<_> = (0..6)
            .flat_map(|y| (0..80).map(move |x| (x, y)))
            .filter(|&(x, y)| every(x, y))
            .collect();
        assert_eq!(found, [(69, 0), (0, 1), (3, 4)]);
        assert!(!set.is_empty());
        assert_eq!(TileSet::of((70, 5), [(70, 1)]), TileSet::default());
        assert!(TileSet::default().is_empty() && !TileSet::default().contains(0, 0));
    }
}
