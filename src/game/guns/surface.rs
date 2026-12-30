//! Where a straight path meets what is solid of a tile that something fills
//! only part of ([`TileShape`]): shots, sight and stones follow the real
//! surface, in the same integer maths as the path itself.

use super::path::{Cell, Path, Point, END};
use crate::game::grid::TRANSFORM_UNITS_PER_TILE as TILE;
use crate::game::world::{TileMap, TileShape, PARTS};

/// What a part of a shape is in the units of a path.
const PART: i64 = TILE / PARTS as i64;

impl Path {
    /// Where the path meets what is solid of a tile filled as `shape`, while
    /// it is in it: from `cell` until `leaves`, both along the path.
    /// `None` when it passes the tile without touching any.
    pub fn meets(&self, shape: TileShape, cell: Cell, leaves: i64) -> Option<i64> {
        let corner = (cell.x * TILE, cell.y * TILE);
        let outline = &shape.facts().outline;
        let place = |&(x, y): &(i32, i32)| {
            let on = |v: i32, corner: i64| corner + i64::from(v) * PART;
            (on(x, corner.0), on(y, corner.1))
        };
        // Everywhere it crosses the outline: between two of those it is all
        // inside or all out.
        let mut cuts = vec![cell.t, leaves];
        for (from, to) in outline.iter().zip(outline.iter().cycle().skip(1)) {
            let crossed = self.crosses(place(from), place(to));
            cuts.extend(crossed.filter(|t| (cell.t..leaves).contains(t)));
        }
        cuts.sort_unstable();
        cuts.windows(2).find_map(|stretch| {
            let (from, to) = (stretch[0], stretch[1]);
            let (x, y) = self.at(from + (to - from) / 2);
            let on = |v: i64, corner: i64| v - corner;
            let inside = is_within(outline, (on(x, corner.0), on(y, corner.1)));
            (from < to && inside).then_some(from)
        })
    }

    /// Where the path crosses the line from `from` to `to`.
    fn crosses(&self, from: Point, to: Point) -> Option<i64> {
        let wide = |a: i64, b: i64| i128::from(b - a);
        let way = (wide(self.a.0, self.b.0), wide(self.a.1, self.b.1));
        let edge = (wide(from.0, to.0), wide(from.1, to.1));
        let start = (wide(self.a.0, from.0), wide(self.a.1, from.1));
        let cross = |a: (i128, i128), b: (i128, i128)| a.0 * b.1 - a.1 * b.0;
        let across = cross(way, edge);
        if across == 0 {
            return None;
        }
        let along = cross(start, way) * across.signum();
        if !(0..=across.abs()).contains(&along) {
            return None;
        }
        let t = cross(start, edge) * i128::from(END) / across;
        i64::try_from(t).ok()
    }

    /// Where the path is stopped by the tile of `map` it enters as
    /// `cells[i]`, which stops it where it is solid; `None` when it passes
    /// the open part.
    pub fn stopped_in(&self, map: &TileMap, cells: &[Cell], i: usize) -> Option<i64> {
        let cell = cells[i];
        let on = u16::try_from(cell.x).ok().zip(u16::try_from(cell.y).ok());
        let Some(shape) = on.and_then(|(x, y)| map.shape(x, y)) else {
            return Some(cell.t);
        };
        self.meets(shape, cell, cells.get(i + 1).map_or(END, |next| next.t))
    }
}

/// Whether point `(x, y)` of a tile, in the units of a path, is inside
/// `outline`.
pub fn is_within(outline: &[(i32, i32)], (x, y): Point) -> bool {
    let mut inside = false;
    for (a, b) in outline.iter().zip(outline.iter().cycle().skip(1)) {
        let [ax, ay, bx, by] = [a.0, a.1, b.0, b.1].map(|v| i64::from(v) * PART);
        if (ay > y) != (by > y) {
            // Left of the edge: compared without dividing.
            let left = (x - ax) * (by - ay) < (bx - ax) * (y - ay);
            inside ^= left == (by > ay);
        }
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::{ShapeForm, TileKind};

    /// Where a path from `a` to `b`, in 64ths of a tile, is stopped by a
    /// wall of `form` turned `turn` on tile (1, 1), in 64ths too.
    fn hit(form: ShapeForm, turn: u8, a: Point, b: Point) -> Option<Point> {
        let mut map = TileMap::filled(3, 3, TileKind::Floor);
        map.set_tile(1, 1, TileKind::Wall).unwrap();
        map.set_shape(1, 1, Some(TileShape::new(form, turn, false)))
            .unwrap();
        let path = Path {
            a: (a.0 * PART, a.1 * PART),
            b: (b.0 * PART, b.1 * PART),
        };
        let cells = path.cells();
        let i = cells.iter().position(|c| (c.x, c.y) == (1, 1))?;
        let (x, y) = path.at(path.stopped_in(&map, &cells, i)?);
        let round = |v: i64| (v + PART / 2).div_euclid(PART);
        Some((round(x), round(y)))
    }

    #[test]
    fn a_path_stops_at_the_surface() {
        // Solid at the lower left: along the row of its middle.
        let slant = ShapeForm::Slant;
        assert_eq!(hit(slant, 0, (180, 96), (10, 96)), Some((96, 96)));
        assert_eq!(hit(slant, 0, (10, 96), (180, 96)), Some((64, 96)));
        // Down onto it, a quarter of the way over.
        assert_eq!(hit(slant, 0, (80, 0), (80, 190)), Some((80, 80)));
        // Across its open corner.
        assert_eq!(hit(slant, 0, (90, 10), (180, 90)), None);
        // Starting inside it.
        assert_eq!(hit(slant, 0, (70, 120), (180, 120)), Some((70, 120)));
    }

    #[test]
    fn a_hollow_corner_is_missed_where_a_round_one_is_hit() {
        let past = ((90, 10), (190, 110));
        let (a, b) = past;
        let nearer = ((70, 66), (126, 122));
        assert_eq!(hit(ShapeForm::Round, 0, a, b), None);
        let (a, b) = nearer;
        assert!(hit(ShapeForm::Round, 0, (a.0 + 10, a.1), (b.0, b.1 + 5)).is_some());
        assert_eq!(
            hit(ShapeForm::Hollow, 0, (a.0 + 20, a.1), (b.0, b.1 - 20)),
            None
        );
        // The notch: into the quarter that is gone, and on to its back.
        let notch = ShapeForm::Notch;
        assert_eq!(hit(notch, 0, (180, 70), (10, 70)), Some((96, 70)));
    }

    #[test]
    fn nothing_slips_between_two_slants_that_meet_at_a_corner() {
        // A slanted wall two thick, rising to the right.
        let mut map = TileMap::filled(5, 5, TileKind::Floor);
        for (x, y, turn) in [(1, 2, 3), (2, 1, 3), (2, 2, 1), (3, 1, 1)] {
            map.set_tile(x, y, TileKind::Wall).unwrap();
            map.set_shape(x, y, Some(TileShape::new(ShapeForm::Slant, turn, false)))
                .unwrap();
        }
        let path = Path {
            a: (TILE, TILE),
            b: (3 * TILE, 3 * TILE),
        };
        for path in [
            path,
            Path {
                a: path.b,
                b: path.a,
            },
        ] {
            let cells = path.cells();
            let stopped = (0..cells.len()).any(|i| {
                let (x, y) = (cells[i].x as u16, cells[i].y as u16);
                map.tile(x, y) == Some(TileKind::Wall) && path.stopped_in(&map, &cells, i).is_some()
            });
            assert!(stopped);
        }
    }
}
