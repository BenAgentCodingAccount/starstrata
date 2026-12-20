//! The geometry of one tick of flight: a straight piece of path through a
//! grid's tiles, in integer maths. Points are in 1/65536 tiles; a place
//! along the path is a fraction `t` from 0 (its start) to [`END`].

use crate::game::grid::TRANSFORM_UNITS_PER_TILE as TILE;

/// `t` at the end of a path.
pub const END: i64 = 1 << 32;

/// A point, in 1/65536 tiles.
pub type Point = (i64, i64);

/// The straight path from `a` to `b`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Path {
    /// Where it starts.
    pub a: Point,
    /// Where it ends.
    pub b: Point,
}

/// A tile the path enters, and where.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    /// Tile column (may be off the map).
    pub x: i64,
    /// Tile row.
    pub y: i64,
    /// Where the path enters it (0 for the one it starts in).
    pub t: i64,
}

impl Path {
    /// The point at `t`.
    pub fn at(&self, t: i64) -> Point {
        let mix = |a: i64, b: i64| {
            let step = i128::from(b - a) * i128::from(t) / i128::from(END);
            a + step as i64
        };
        (mix(self.a.0, self.b.0), mix(self.a.1, self.b.1))
    }

    /// The stretch of the path inside the box from `lo` to `hi`, as its
    /// first and last `t`; `None` when it misses or only touches it.
    pub fn inside(&self, lo: Point, hi: Point) -> Option<(i64, i64)> {
        let mut first = 0;
        let mut last = END;
        let axes = [
            (self.a.0, self.b.0, lo.0, hi.0),
            (self.a.1, self.b.1, lo.1, hi.1),
        ];
        for (a, b, lo, hi) in axes {
            if a == b {
                if a < lo || a >= hi {
                    return None;
                }
                continue;
            }
            let (near, far) = (crossing(a, b, lo), crossing(a, b, hi));
            first = first.max(near.min(far));
            last = last.min(near.max(far));
        }
        (first < last).then_some((first, last))
    }

    /// Every tile the path passes through, in order, starting with the one
    /// it starts in. Through a corner exactly, it goes across before it
    /// goes down, so it never slips between two walls that meet there.
    pub fn cells(&self) -> Vec<Cell> {
        let mut lines = edges(self.a.0, self.b.0, true);
        lines.extend(edges(self.a.1, self.b.1, false));
        lines.sort_by_key(|&(t, across)| (t, !across));
        let mut cell = Cell {
            x: self.a.0.div_euclid(TILE),
            y: self.a.1.div_euclid(TILE),
            t: 0,
        };
        let mut out = vec![cell];
        for (t, across) in lines {
            if across {
                cell.x += (self.b.0 - self.a.0).signum();
            } else {
                cell.y += (self.b.1 - self.a.1).signum();
            }
            cell.t = t;
            out.push(cell);
        }
        out
    }
}

/// Where a path from `a` to `b` on one axis reaches `line` (held to within
/// a path's length either side, so it always fits).
fn crossing(a: i64, b: i64, line: i64) -> i64 {
    let t = i128::from(line - a) * i128::from(END) / i128::from(b - a);
    t.clamp(-i128::from(END), 2 * i128::from(END)) as i64
}

/// The tile edges a path from `a` to `b` on one axis crosses, as
/// `(t, across)`. An edge it ends on exactly is the next path's.
fn edges(a: i64, b: i64, across: bool) -> Vec<(i64, bool)> {
    let lines = if b > a {
        a.div_euclid(TILE) + 1..=(b - 1).div_euclid(TILE)
    } else {
        b.div_euclid(TILE) + 1..=a.div_euclid(TILE)
    };
    lines
        .map(|line| (crossing(a, b, line * TILE), across))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const HALF: i64 = TILE / 2;

    fn path(a: (i64, i64), b: (i64, i64)) -> Path {
        Path { a, b }
    }

    fn tiles(path: Path) -> Vec<(i64, i64)> {
        path.cells().iter().map(|c| (c.x, c.y)).collect()
    }

    #[test]
    fn a_path_names_every_tile_it_passes_in_order() {
        let mid = |x: i64, y: i64| (x * TILE + HALF, y * TILE + HALF);
        let right = path(mid(1, 2), mid(4, 2));
        assert_eq!(tiles(right), [(1, 2), (2, 2), (3, 2), (4, 2)]);
        let left = path(mid(1, 0), mid(-1, 0));
        assert_eq!(tiles(left), [(1, 0), (0, 0), (-1, 0)]);
        assert_eq!(tiles(path(mid(3, 3), mid(3, 3))), [(3, 3)]);
        // Through the corner: across first, then down.
        assert_eq!(tiles(path(mid(0, 0), mid(1, 1))), [(0, 0), (1, 0), (1, 1)]);
        let half_way = right.cells()[2];
        assert_eq!(half_way.t, END / 2);
    }

    #[test]
    fn two_paths_end_to_end_miss_no_tile_and_repeat_only_the_joint() {
        for (a, b, c) in [(HALF, 2 * TILE, 3 * TILE + HALF), (3 * TILE, TILE, -HALF)] {
            let mut joined = tiles(path((a, 0), (b, 0)));
            joined.extend(tiles(path((b, 0), (c, 0))));
            joined.dedup();
            assert_eq!(joined, tiles(path((a, 0), (c, 0))));
        }
    }

    #[test]
    fn a_path_crosses_a_box_or_misses_it() {
        let across = path((0, HALF), (4 * TILE, HALF));
        let hit = across.inside((TILE, 0), (2 * TILE, TILE));
        assert_eq!(hit, Some((END / 4, END / 2)));
        assert_eq!(across.inside((TILE, TILE), (2 * TILE, 2 * TILE)), None);
        assert_eq!(across.inside((5 * TILE, 0), (6 * TILE, TILE)), None);
        assert_eq!(across.at(END / 4), (TILE, HALF));
    }
}
