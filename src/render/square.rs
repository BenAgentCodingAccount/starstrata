//! A see-through square on a tile, for what a tool would change
//! (`build_preview.rs`) and the rock a mining module is on (`drilling.rs`).

use crate::game::TRANSFORM_UNITS_PER_TILE as TILE;
use crate::render::snapshot::{Color, Dab};

/// The outline's width.
const EDGE: i64 = TILE / 16;

/// A see-through square on tile `(x, y)`, as bright in the dark: its
/// fill, then its four edges.
pub(super) fn square(x: u16, y: u16, fill: Color, edge: Color) -> impl Iterator<Item = Dab> {
    let (cx, cy) = (
        i64::from(x) * TILE + TILE / 2,
        i64::from(y) * TILE + TILE / 2,
    );
    let half = TILE / 2 - EDGE / 2;
    let fill = dab((cx, cy), (TILE, TILE), fill);
    let edges = [
        ((cx, cy - half), (TILE, EDGE)),
        ((cx, cy + half), (TILE, EDGE)),
        ((cx - half, cy), (EDGE, TILE)),
        ((cx + half, cy), (EDGE, TILE)),
    ]
    .map(|(at, size)| dab(at, size, edge));
    std::iter::once(fill).chain(edges)
}

fn dab(at: (i64, i64), size: (i64, i64), color: Color) -> Dab {
    Dab {
        at,
        size,
        angle: 0,
        picture: None,
        color,
        glow: true,
    }
}
