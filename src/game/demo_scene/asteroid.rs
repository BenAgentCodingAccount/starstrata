//! The demo asteroid: a lump of rock with ore in it, north-east of the
//! station, for a ship with a mining module ([`crate::game::mining`]).

use crate::game::grid::GridTransform;
use crate::game::world::{TileKind, TileMap, Underlay};

/// Where the asteroid lies, still: north of the way to the outpost, clear
/// of the docked shuttle (whose map ends at x 130, y 101).
pub const ASTEROID_TRANSFORM: GridTransform = GridTransform::at_tile(134, 58, 0);

/// The asteroid from the top: `*` is rock, `.` Space.
pub const ASTEROID_PLAN: [&str; 11] = [
    "....****.....",
    "..********...",
    ".**********..",
    ".***********.",
    "*************",
    "*************",
    "************.",
    ".***********.",
    ".*********...",
    "...*******...",
    ".....***.....",
];

/// The asteroid's tiles, in its own coordinates.
pub fn build_asteroid() -> TileMap {
    let (width, height) = (ASTEROID_PLAN[0].len(), ASTEROID_PLAN.len());
    let mut map = TileMap::filled(width as u16, height as u16, TileKind::Space);
    map.set_underlay(Underlay::Space);
    for (y, row) in (0..).zip(ASTEROID_PLAN) {
        for (x, c) in (0..).zip(row.chars()) {
            let _ = map.set_subfloor(x, y, false);
            if c == '*' {
                let _ = map.set_tile(x, y, TileKind::Rock);
            }
        }
    }
    map
}
