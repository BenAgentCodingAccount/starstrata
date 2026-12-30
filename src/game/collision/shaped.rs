//! How far two tiles overlap when something fills only part of either
//! ([`TileShape`]): the separating axis test on what is solid of them, piece
//! by piece, since a hollow or a notched one is not convex. Whole tiles
//! never come here ([`super::geometry::square_overlap`]).

use std::sync::LazyLock;

use super::geometry::Turn;
use super::{CONTACT_SLACK, HALF_TILE};
use crate::game::grid::TRANSFORM_UNITS_PER_TILE as TILE;
use crate::game::world::{ShapeForm, TileShape, PARTS};

type Point = (i64, i64);

/// A convex piece of what is solid, from the middle of its tile, with the
/// way each of its edges faces, one long in 2.30 fixed point.
struct Piece {
    corners: Vec<Point>,
    faces: Vec<Point>,
}

/// A whole tile, then each shape by its number.
static SOLIDS: LazyLock<Vec<Vec<Piece>>> = LazyLock::new(|| {
    let whole = vec![Piece::new(&[
        (0, 0),
        (PARTS, 0),
        (PARTS, PARTS),
        (0, PARTS),
    ])];
    std::iter::once(whole)
        .chain(TileShape::all().map(pieces))
        .collect()
});

/// What is solid of `shape`, in convex pieces.
fn pieces(shape: TileShape) -> Vec<Piece> {
    let o = &shape.facts().outline;
    match shape.form() {
        // A fan of triangles from the corner that is solid.
        ShapeForm::Hollow => {
            let corner = o[o.len() - 1];
            let rim = &o[..o.len() - 1];
            rim.windows(2)
                .map(|edge| Piece::new(&[corner, edge[0], edge[1]]))
                .collect()
        }
        // The two halves of what is left, cut from the notch's inner corner.
        ShapeForm::Notch => vec![
            Piece::new(&[o[0], o[1], o[2], o[5]]),
            Piece::new(&[o[2], o[3], o[4], o[5]]),
        ],
        _ => vec![Piece::new(o)],
    }
}

impl Piece {
    fn new(outline: &[(i32, i32)]) -> Self {
        let place = |v: i32| i64::from(v) * TILE / i64::from(PARTS) - HALF_TILE;
        let corners: Vec<Point> = outline.iter().map(|&(x, y)| (place(x), place(y))).collect();
        let edges = corners.iter().zip(corners.iter().cycle().skip(1));
        let faces = edges.map(|(a, b)| {
            let (x, y) = (i128::from(b.1 - a.1), i128::from(a.0 - b.0));
            // Measured finely, so the way is good to the last few bits.
            let long = ((x * x + y * y) as u128).isqrt() as i128;
            let one = |v: i128| ((v << 30) / long.max(1)) as i64;
            (one(x), one(y))
        });
        Piece {
            faces: faces.collect(),
            corners,
        }
    }

    /// How far it reaches along `face`: from and to.
    fn along(corners: &[Point], face: Point) -> (i64, i64) {
        let on = corners.iter().map(|&(x, y)| dot((x, y), face));
        on.fold((i64::MAX, i64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)))
    }
}

/// `(x, y)` along a way one long in 2.30 fixed point.
fn dot((x, y): Point, (fx, fy): Point) -> i64 {
    let sum = i128::from(x) * i128::from(fx) + i128::from(y) * i128::from(fy);
    (sum >> 30) as i64
}

/// How far a moving tile overlaps another, as [`square_overlap`] tells of two
/// whole ones: `(dx, dy)` is its middle from the other's, `turn` how it is
/// turned, and `shapes` its shape and the other's.
///
/// [`square_overlap`]: super::geometry::square_overlap
pub(super) fn shaped_overlap(
    turn: &Turn,
    (dx, dy): Point,
    shapes: (Option<TileShape>, Option<TileShape>),
) -> i64 {
    let solid = |shape: Option<TileShape>| &SOLIDS[shape.map_or(0, |s| s.index() + 1)];
    let mut depth = 0;
    for moving in solid(shapes.0) {
        let turned = |p: &Point, by: Point| {
            let (x, y) = turn.turned(*p);
            (x + by.0, y + by.1)
        };
        let corners: Vec<Point> = moving.corners.iter().map(|p| turned(p, (dx, dy))).collect();
        let faces: Vec<Point> = moving.faces.iter().map(|p| turned(p, (0, 0))).collect();
        for other in solid(shapes.1) {
            let faces = faces.iter().chain(&other.faces);
            let least = faces.map(|&face| {
                let (a, b) = (
                    Piece::along(&corners, face),
                    Piece::along(&other.corners, face),
                );
                (a.1 - b.0).min(b.1 - a.0)
            });
            depth = depth.max(least.min().unwrap_or(0));
        }
    }
    if depth > CONTACT_SLACK {
        depth
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::super::geometry::square_overlap;
    use super::*;

    fn shape(form: ShapeForm, turn: u8) -> Option<TileShape> {
        Some(TileShape::new(form, turn, false))
    }

    #[test]
    fn whole_tiles_overlap_as_much_as_ever() {
        for angle in [0, 3_000, 8_192, 16_384, 40_000] {
            let turn = Turn::new(angle);
            for at in [(TILE, 0), (TILE - 900, 300), (30_000, -50_000), (0, 0)] {
                let (shaped, square) = (
                    shaped_overlap(&turn, at, (None, None)),
                    square_overlap(&turn, at.0, at.1),
                );
                assert!((shaped - square).abs() <= 8, "{angle} {at:?}");
            }
        }
    }

    #[test]
    fn a_hull_slides_past_a_cut_corner() {
        let still = Turn::new(0);
        // A whole tile up and to the right of a slant solid at the lower
        // left, a third of a tile into its square.
        let at = (TILE * 2 / 3, -TILE * 2 / 3);
        assert!(square_overlap(&still, at.0, at.1) > 0);
        let slant = shape(ShapeForm::Slant, 0);
        assert_eq!(shaped_overlap(&still, at, (None, slant)), 0);
        // From the other side it is as solid as ever.
        let back = (-TILE * 2 / 3, TILE * 2 / 3);
        assert!(shaped_overlap(&still, back, (None, slant)) > 0);
        // Two slants lie face to face, and no nearer.
        let facing = shape(ShapeForm::Slant, 2);
        assert_eq!(shaped_overlap(&still, (0, 0), (facing, slant)), 0);
        assert!(shaped_overlap(&still, (-900, 900), (facing, slant)) > 900);
        // Turned half round, the same slant faces it.
        let half = Turn::new(32_768);
        assert_eq!(shaped_overlap(&half, (0, 0), (slant, slant)), 0);
    }

    #[test]
    fn a_corner_fits_into_a_hollow_and_a_notch() {
        let still = Turn::new(0);
        let (hollow, notch) = (shape(ShapeForm::Hollow, 0), shape(ShapeForm::Notch, 0));
        let half = (TILE / 2, -TILE / 2);
        assert_eq!(shaped_overlap(&still, half, (None, notch)), 0);
        assert!(shaped_overlap(&still, (TILE / 2 - 900, -TILE / 2), (None, notch)) > 0);
        assert_eq!(shaped_overlap(&still, half, (None, hollow)), 0);
        let round = shape(ShapeForm::Round, 0);
        assert!(shaped_overlap(&still, half, (None, round)) > 0);
    }
}
