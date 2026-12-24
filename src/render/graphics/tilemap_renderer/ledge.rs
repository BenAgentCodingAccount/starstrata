//! Open-space ledges: the cut edge of the deck drawn on an open tile on
//! each side where it borders a floor (`docs/design/z-levels.md`,
//! *Drawing*).

use super::masks::{mask_file_name, side_mask};
use crate::game::world::TileKind;
use crate::render::snapshot::RenderSnapshot;

/// Side mask of the ledges on open tile `(x, y)`: a bit for each side
/// (**N = 1, E = 2, S = 4, W = 8**) whose neighbour is in bounds and has a
/// deck edge, which is any tile but Open and Space. Render-only.
pub fn ledge_mask(snapshot: &RenderSnapshot, x: u32, y: u32) -> u8 {
    side_mask(snapshot, x, y, |idx| {
        let kind = snapshot.tiles.get(idx);
        kind.is_some_and(|k| !matches!(k, TileKind::Open | TileKind::Space))
    })
}

/// The folder of the ledge overlays, under `assets/sprites/`.
pub const LEDGE_DIR: &str = "tiles/open_edge";

/// File name of the ledge image for a side mask (1-15), in
/// [`LEDGE_DIR`]: mask 10 (E+W) is `open_edge_ew.png`.
pub fn ledge_file_name(mask: u8) -> String {
    mask_file_name("open_edge", mask)
}
