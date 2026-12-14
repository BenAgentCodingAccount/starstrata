//! Open-space ledges: the cut edge of the deck drawn on an open tile on
//! each side where it borders a floor (`docs/design/z-levels.md`,
//! *Drawing*).

use super::masks::mask_letters;
use crate::game::world::TileKind;
use crate::render::snapshot::RenderSnapshot;

/// Side mask of the ledges on open tile `(x, y)`: a bit for each side
/// (**N = 1, E = 2, S = 4, W = 8**) whose neighbour is in bounds and has a
/// deck edge, which is any tile but Open and Space. Render-only.
pub fn ledge_mask(snapshot: &RenderSnapshot, x: u32, y: u32) -> u8 {
    let deck = |nx: Option<u32>, ny: Option<u32>| -> bool {
        let (Some(nx), Some(ny)) = (nx, ny) else {
            return false;
        };
        nx < snapshot.width
            && ny < snapshot.height
            && snapshot
                .tiles
                .get(ny as usize * snapshot.width as usize + nx as usize)
                .is_some_and(|k| !matches!(k, TileKind::Open | TileKind::Space))
    };
    let sides = [
        (1, Some(x), y.checked_sub(1)),
        (2, x.checked_add(1), Some(y)),
        (4, Some(x), y.checked_add(1)),
        (8, x.checked_sub(1), Some(y)),
    ];
    sides
        .into_iter()
        .filter(|&(_, nx, ny)| deck(nx, ny))
        .fold(0, |mask, (bit, _, _)| mask | bit)
}

/// The folder of the ledge overlays, under `assets/sprites/`.
pub const LEDGE_DIR: &str = "tiles/open_edge";

/// File name of the ledge image for a side mask (1-15), in
/// [`LEDGE_DIR`]: mask 10 (E+W) is `open_edge_ew.png`.
pub fn ledge_file_name(mask: u8) -> String {
    format!("open_edge_{}.png", mask_letters(mask))
}
