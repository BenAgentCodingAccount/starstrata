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
    let (width, height) = (snapshot.width, snapshot.height);
    let joined = |nx: u32, ny: u32| -> bool {
        if nx >= width || ny >= height {
            return false;
        }
        let idx = (ny as usize) * (width as usize) + (nx as usize);
        snapshot.laid.at(idx).contains(kind)
            || snapshot.tiles.get(idx).is_some_and(|t| joins.contains(t))
    };
    let mut mask: u8 = 0;
    if y > 0 && joined(x, y - 1) {
        mask |= 1;
    }
    if joined(x + 1, y) {
        mask |= 2;
    }
    if joined(x, y + 1) {
        mask |= 4;
    }
    if x > 0 && joined(x - 1, y) {
        mask |= 8;
    }
    mask
}

/// File name of a variant image, given the kind's picture `name` (the last
/// part of its sprite key, `cable` for `subfloor/cable`) and a side mask:
/// the letters of the set bits in the order n, e, s, w, or `none` for
/// mask 0. Example: mask 10 (E+W) of a cable is `cable_ew.png`.
pub fn laid_variant_file_name(name: &str, mask: u8) -> String {
    match mask_letters(mask) {
        letters if letters.is_empty() => format!("{name}_none.png"),
        letters => format!("{name}_{letters}.png"),
    }
}
