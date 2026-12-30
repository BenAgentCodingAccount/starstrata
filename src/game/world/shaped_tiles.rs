//! The shaped tiles of one map ([`TileShape`]), by place, with a bit for
//! each tile that says whether it is one: nearly every tile isn't, and air,
//! light and shots ask of each they pass. Another bit says whether one is
//! beside it, so that air and light need not ask four times more.

use std::collections::BTreeMap;

use super::{TileShape, BESIDE};

#[derive(Debug, Clone, Default)]
pub(super) struct ShapedTiles {
    by_place: BTreeMap<(u16, u16), TileShape>,
    /// Row by row, 64 tiles each, as far as the last one ever shaped.
    /// Follows from `by_place`.
    bits: Vec<u64>,
    /// The same, for tiles that are shaped or have one on a side.
    near: Vec<u64>,
}

impl PartialEq for ShapedTiles {
    fn eq(&self, other: &Self) -> bool {
        self.by_place == other.by_place
    }
}

impl Eq for ShapedTiles {}

/// The word and the bit of the tile at `(x, y)` of a map `width` wide.
fn bit((x, y): (u16, u16), width: u16) -> (usize, u64) {
    let idx = usize::from(y) * usize::from(width) + usize::from(x);
    (idx / 64, 1 << (idx % 64))
}

/// Set or clear `bit`, making room for it.
fn mark(bits: &mut Vec<u64>, (word, bit): (usize, u64), on: bool) {
    if bits.len() <= word {
        bits.resize(word + 1, 0);
    }
    match on {
        true => bits[word] |= bit,
        false => bits[word] &= !bit,
    }
}

/// The tile at `(x, y)` and those on its sides.
fn round((x, y): (u16, u16)) -> impl Iterator<Item = (u16, u16)> {
    let sides = BESIDE.into_iter().chain([(0, 0)]);
    sides.filter_map(move |(dx, dy)| x.checked_add_signed(dx).zip(y.checked_add_signed(dy)))
}

impl ShapedTiles {
    /// The shape at `at`, on a map `width` wide.
    #[inline]
    pub fn get(&self, at: (u16, u16), width: u16) -> Option<TileShape> {
        let (word, bit) = bit(at, width);
        // Off the map's right side a bit may be another tile's.
        match self.bits.get(word) {
            Some(bits) if bits & bit != 0 => self.by_place.get(&at).copied(),
            _ => None,
        }
    }

    /// Put `shape` at `at`, or none. Returns what was there.
    pub fn set(
        &mut self,
        at: (u16, u16),
        width: u16,
        shape: Option<TileShape>,
    ) -> Option<TileShape> {
        let old = match shape {
            Some(shape) => self.by_place.insert(at, shape),
            None => self.by_place.remove(&at),
        };
        if old.is_some() != shape.is_some() {
            mark(&mut self.bits, bit(at, width), shape.is_some());
            for (x, y) in round(at).filter(|at| at.0 < width) {
                let near = round((x, y)).any(|at| self.by_place.contains_key(&at));
                mark(&mut self.near, bit((x, y), width), near);
            }
        }
        old
    }

    /// Whether the tile at `at` is shaped or has one on a side.
    #[inline]
    pub fn is_near(&self, at: (u16, u16), width: u16) -> bool {
        let (word, bit) = bit(at, width);
        self.near.get(word).is_some_and(|bits| bits & bit != 0)
    }

    /// Every one, by `(x, y)`.
    pub fn all(&self) -> &BTreeMap<(u16, u16), TileShape> {
        &self.by_place
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_put_is_found_there_and_nowhere_else() {
        let shape = TileShape::all().next();
        let mut tiles = ShapedTiles::default();
        assert_eq!(tiles.set((3, 9), 10, None), None);
        assert_eq!(tiles.set((3, 9), 10, shape), None);
        assert_eq!(tiles.get((3, 9), 10), shape);
        // Past the map's side, where its bit is that of (3, 9).
        assert_eq!(tiles.get((13, 8), 10), None);
        assert_eq!(tiles.get((4, 9), 10), None);
        assert!([(3, 9), (4, 9), (3, 8)]
            .iter()
            .all(|&at| tiles.is_near(at, 10)));
        assert!(!tiles.is_near((4, 8), 10) && !tiles.is_near((5, 9), 10));
        assert_eq!(tiles.set((3, 9), 10, None), shape);
        assert_eq!(tiles, ShapedTiles::default());
        assert!(!tiles.is_near((4, 9), 10));
        assert_eq!(tiles.get((3, 9), 10), None);
    }
}
