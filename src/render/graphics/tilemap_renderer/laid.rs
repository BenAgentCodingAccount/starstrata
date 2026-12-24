//! Things laid on the subfloor (cables): which sides each one runs to, its
//! variant file names, and its images ([`LaidArt`]). They are drawn over
//! the tile they lie under where they show ([`crate::render::snapshot::LaidView`]).

use super::*;
use crate::game::world::SubfloorKind;

/// The art of one kind of subfloor thing: an image per side mask (see
/// [`laid_mask`]), and the tile kinds it runs into besides itself
/// (`joins` in `subfloor.ron`).
#[derive(Debug, Default)]
pub struct LaidArt {
    /// Images by side mask.
    pub sprites: MaskSprites,
    /// Tile kinds it visibly runs into.
    pub joins: Vec<TileKind>,
}

/// Side mask of the `kind` laid at `(x, y)`: which neighbours it runs to.
///
/// Bits: **N = 1, E = 2, S = 4, W = 8**. A bit is set when that side's
/// neighbour is in bounds and has the same kind laid on it (shown or not:
/// a cable running under a floor plate still joins the bare one), or is a
/// tile of a kind in `joins` (a machine, lamp or riser for a cable).
/// Diagonals never count.
///
/// Reads only the snapshot. Render-only: changes nothing in the
/// simulation.
pub fn laid_mask(
    snapshot: &RenderSnapshot,
    kind: SubfloorKind,
    joins: &[TileKind],
    x: u32,
    y: u32,
) -> u8 {
    side_mask(snapshot, x, y, |idx| {
        let kind_there = snapshot.tiles.get(idx);
        snapshot.laid.at(idx).contains(kind) || kind_there.is_some_and(|t| joins.contains(t))
    })
}
