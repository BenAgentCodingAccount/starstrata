//! How tiles that fill only part of their square ([`TileShape`]) join what
//! is round them, and what shows beside them.

use super::*;
use crate::game::world::TileShape;

/// Whether what of a side is solid, `own`, is met all along by `other`.
fn is_met(own: (i32, i32), other: (i32, i32)) -> bool {
    own.0 < own.1 && other.0 <= own.0 && other.1 >= own.1
}

impl TilemapRenderer {
    /// The sides (N 1, E 2, S 4, W 8) on which the shaped tile at
    /// `(tx, ty)` runs on into the hull beside it.
    pub fn shape_mask(
        &self,
        snapshot: &RenderSnapshot,
        (tx, ty): (u32, u32),
        shape: TileShape,
    ) -> u8 {
        let hull = self.join_mask(snapshot, tx, ty);
        let idx = ty as usize * snapshot.width as usize + tx as usize;
        let beside = [
            idx.wrapping_sub(snapshot.width as usize),
            idx + 1,
            idx + snapshot.width as usize,
            idx.wrapping_sub(1),
        ];
        let meets = |side: usize| {
            let other = snapshot.shape_at(beside[side]);
            let other = other.map_or((0, crate::game::world::PARTS), |s| s.side((side + 2) % 4));
            hull & 1 << side != 0 && is_met(shape.side(side), other)
        };
        (0..4).filter(|&side| meets(side)).map(|s| 1 << s).sum()
    }
}

impl RenderSnapshot {
    /// The shape of the tile at row-major index `idx`, if it doesn't fill
    /// its square.
    pub fn shape_at(&self, idx: usize) -> Option<TileShape> {
        self.shapes.get(idx).copied().flatten()
    }

    /// Whether the open part of the tile of `shape` at `(x, y)` lies in
    /// space: then nothing is drawn there, and else the floor is.
    pub fn is_open_to_space(&self, x: u32, y: u32, shape: TileShape) -> bool {
        let space = |idx: usize| self.tiles.get(idx) == Some(&TileKind::Space);
        let beside = side_mask(self, x, y, |idx| !space(idx));
        (0..4).any(|side| {
            let (from, to) = shape.side(side);
            to - from < crate::game::world::PARTS && beside & 1 << side == 0
        })
    }
}
