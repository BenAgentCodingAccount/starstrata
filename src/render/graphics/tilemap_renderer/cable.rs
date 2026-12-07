//! Cable connections: the mask of a cable tile and its variant file name.

use super::*;

/// Connection mask for a cable tile: which neighbours it connects to.
///
/// Bits: **N = 1, E = 2, S = 4, W = 8**. A bit is set when that side's
/// neighbour tile is in bounds and is a cable, machine, lamp or cable riser,
/// so a cable visibly runs into what it feeds or carries power up and down.
/// Diagonals never count. Out-of-bounds counts as not connected.
///
/// Read only `snapshot.tiles` / `width` / `height`. Render-only: changes
/// nothing in the simulation.
#[cfg(feature = "graphics")]
pub fn cable_mask(snapshot: &RenderSnapshot, x: u32, y: u32) -> u8 {
    let mut mask: u8 = 0;
    let width = snapshot.width;
    let height = snapshot.height;

    let connected = |nx: u32, ny: u32| -> bool {
        nx < width
            && ny < height
            && matches!(
                snapshot
                    .tiles
                    .get((ny as usize) * (width as usize) + (nx as usize)),
                Some(TileKind::Cable | TileKind::Machine | TileKind::Lamp | TileKind::CableRiser)
            )
    };

    // N = 1
    if y > 0 && connected(x, y - 1) {
        mask |= 1;
    }
    // E = 2
    if let Some(nx) = x.checked_add(1) {
        if connected(nx, y) {
            mask |= 2;
        }
    }
    // S = 4
    if let Some(ny) = y.checked_add(1) {
        if connected(x, ny) {
            mask |= 4;
        }
    }
    // W = 8
    if x > 0 && connected(x - 1, y) {
        mask |= 8;
    }
    mask
}

/// File name for a cable variant sprite, given a connection mask.
///
/// Letters of the set bits are appended in the order n, e, s, w. Mask 0 is
/// `cable_none.png`. Example: mask 10 (E+W) → `cable_ew.png`.
#[cfg(feature = "graphics")]
pub fn cable_variant_file_name(mask: u8) -> String {
    let mut name = String::from("cable_");
    if mask & 1 != 0 {
        name.push('n');
    }
    if mask & 2 != 0 {
        name.push('e');
    }
    if mask & 4 != 0 {
        name.push('s');
    }
    if mask & 8 != 0 {
        name.push('w');
    }
    if name == "cable_" {
        name.push_str("none");
    }
    name.push_str(".png");
    name
}
