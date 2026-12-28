//! Which tiles of a level hold air and what each touches: found once for
//! each state of its tiles and kept, so a step visits only the tiles with
//! air and never asks the tile map.

use super::holds_air;
use crate::game::world::{TileKind, TileMap};

/// The four sides, in the order leaks are counted.
const SIDES: [(i8, i8); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];

/// One tile that holds air.
#[derive(Debug, Clone, Copy)]
pub(super) struct AirTile {
    /// Its place in the row-major arrays.
    pub idx: usize,
    /// Whether the tile to its right, and the one below, holds air too.
    pub right: bool,
    pub down: bool,
    /// Which of [`SIDES`] are open Space, a bit each.
    space: u8,
}

impl AirTile {
    /// Its sides that leak: open Space, but for those `covered` by a dock
    /// pressed against them.
    pub fn leaks(self, width: usize, covered: &[crate::game::dock::PortSide]) -> u64 {
        if covered.is_empty() || self.space == 0 {
            return u64::from(self.space.count_ones());
        }
        let at = ((self.idx % width) as u16, (self.idx / width) as u16);
        let open = |&(i, side): &(usize, (i8, i8))| {
            self.space & (1 << i) != 0 && !covered.contains(&(at, side))
        };
        SIDES.into_iter().enumerate().filter(open).count() as u64
    }
}

/// The air tiles of a level, as of one [`TileMap::air_generation`].
#[derive(Debug, Clone, Default)]
pub(super) struct AirTiles {
    generation: Option<u64>,
    /// Whether each tile holds air, row-major.
    pub mask: Vec<bool>,
    /// Every tile that does, row-major.
    pub tiles: Vec<AirTile>,
}

impl AirTiles {
    /// Find them again if `map` has changed since. Returns whether it had.
    pub fn refresh(&mut self, map: &TileMap) -> bool {
        if self.generation == Some(map.air_generation()) {
            return false;
        }
        self.generation = Some(map.air_generation());
        let (width, height) = (usize::from(map.width()), usize::from(map.height()));
        self.mask.clear();
        self.mask.extend(
            (0..width * height).map(|i| holds_air(map, (i % width) as u16, (i / width) as u16)),
        );
        self.tiles.clear();
        for (idx, _) in self.mask.iter().enumerate().filter(|(_, air)| **air) {
            let (x, y) = (idx % width, idx / width);
            let mut space = 0;
            for (i, (dx, dy)) in SIDES.into_iter().enumerate() {
                let beside = (x as u16)
                    .checked_add_signed(dx.into())
                    .zip((y as u16).checked_add_signed(dy.into()));
                // The map's edge is not a leak: only real Space tiles.
                if beside.and_then(|(x, y)| map.tile(x, y)) == Some(TileKind::Space) {
                    space |= 1 << i;
                }
            }
            self.tiles.push(AirTile {
                idx,
                right: x + 1 < width && self.mask[idx + 1],
                down: y + 1 < height && self.mask[idx + width],
                space,
            });
        }
        true
    }

    /// Whether tile `idx` is known not to hold air, or not known at all.
    pub fn may_be_solid(&self, idx: usize) -> bool {
        self.mask.get(idx) != Some(&true)
    }

    /// The part of the row-major arrays the air tiles lie in.
    pub fn span(&self) -> std::ops::Range<usize> {
        match (self.tiles.first(), self.tiles.last()) {
            (Some(first), Some(last)) => first.idx..last.idx + 1,
            _ => 0..0,
        }
    }
}
