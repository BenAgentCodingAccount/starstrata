//! Shadowcasting: which cells round the viewer are in line of sight, and
//! how far sight carries towards each.
//!
//! Symmetric shadowcasting in four quadrants, with whole-number slopes, so
//! the same surroundings always give the same answer. Each row of a
//! quadrant is split into runs of cells equally hard to see through: an
//! opaque run ends sight there, a pane lets it go on but not as far.

use crate::game::world::PARTS;

/// Distances are in sixteenths of a tile.
pub const UNIT: i32 = 16;
/// A cell nothing is seen through.
pub const OPAQUE: u8 = crate::game::sight::OPAQUE;

/// A slope as `(across, along)`, `along` above 0.
type Slope = (i32, i32);

/// What is solid of a cell, round it, in [`PARTS`] from its upper left
/// corner.
pub type Outline = &'static [(i32, i32)];

/// Part of one row of a quadrant, still to look at.
struct Row {
    depth: i32,
    start: Slope,
    end: Slope,
    /// How far sight carries here, from the viewer.
    reach: i32,
}

/// What `cast` finds: per cell of the square of `2 * radius + 1` cells round
/// the viewer, row-major, how far sight carries in that direction, or 0
/// where something stands in the way. `opacity(dx, dy)` says how hard a cell
/// is to see through, 0 (clear) to [`OPAQUE`].
///
/// `outline(dx, dy)` is what is solid of an opaque cell that is not all so
/// ([`Outline`]): sight goes on past it on either side.
pub fn cast(
    radius: i32,
    opacity: impl Fn(i32, i32) -> u8,
    outline: impl Fn(i32, i32) -> Option<Outline>,
) -> Vec<i32> {
    let side = 2 * radius + 1;
    let mut seen = vec![0; (side * side) as usize];
    let full = (radius + 1) * UNIT;
    seen[((radius * side) + radius) as usize] = full;
    for turn in 0..4 {
        let place = |depth: i32, col: i32| match turn {
            0 => (col, -depth),
            1 => (depth, col),
            2 => (col, depth),
            _ => (-depth, col),
        };
        let mut rows = vec![Row {
            depth: 1,
            start: (-1, 1),
            end: (1, 1),
            reach: full,
        }];
        let mut rows_past = Vec::new();
        while let Some(row) = rows.pop() {
            if row.depth > radius {
                continue;
            }
            let mut runs = Runs {
                row: &row,
                start: row.start,
                last: None,
                next: &mut rows_past,
            };
            for col in first_col(&row)..=last_col(&row) {
                let (dx, dy) = place(row.depth, col);
                let hard = opacity(dx, dy);
                if hard > 0 || is_symmetric(&row, col) {
                    let cell = &mut seen[((dy + radius) * side + dx + radius) as usize];
                    *cell = row.reach.max(*cell);
                }
                let edges = [2 * col - 1, 2 * col + 1].map(|across| (across, 2 * row.depth));
                let solid = match hard == OPAQUE {
                    true => outline(dx, dy).map(|o| covers(o, turn, (row.depth, col), edges)),
                    false => None,
                };
                match solid {
                    None => runs.go_on(edges[0], hard),
                    Some([from, to]) => {
                        runs.go_on(edges[0], 0);
                        runs.go_on(from, hard);
                        runs.go_on(to, 0);
                    }
                }
            }
            runs.finish();
            rows.append(&mut rows_past);
        }
    }
    seen
}

/// The runs of one row that are equally hard to see through, as they are
/// found from its start to its end.
struct Runs<'a> {
    row: &'a Row,
    /// Where the run being looked at starts, and how hard it is.
    start: Slope,
    last: Option<u8>,
    /// The rows seen past the runs that are done.
    next: &'a mut Vec<Row>,
}

impl Runs<'_> {
    /// From `edge` on it is `hard` to see through.
    fn go_on(&mut self, edge: Slope, hard: u8) {
        if let Some(before) = self.last.filter(|&before| before != hard) {
            // Parts of a cell can lie outside the row.
            let edge = if is_less(self.row.end, edge) {
                self.row.end
            } else {
                edge
            };
            if is_less(self.start, edge) {
                self.next.extend(beyond(self.row, before, self.start, edge));
                self.start = edge;
            }
        }
        self.last = Some(hard);
    }

    /// The row ends.
    fn finish(self) {
        if let Some(hard) = self.last.filter(|_| is_less(self.start, self.row.end)) {
            self.next
                .extend(beyond(self.row, hard, self.start, self.row.end));
        }
    }
}

/// Whether slope `a` is less than `b`.
fn is_less(a: Slope, b: Slope) -> bool {
    i64::from(a.0) * i64::from(b.1) < i64::from(b.0) * i64::from(a.1)
}

/// From which slope to which `outline` hides what is behind it, in the cell
/// `depth` along and `col` across the quadrant `turn`, between its `edges`.
fn covers(
    outline: Outline,
    turn: i32,
    (depth, col): (i32, i32),
    [from, to]: [Slope; 2],
) -> [Slope; 2] {
    let half = PARTS / 2;
    let slope = |&(x, y): &(i32, i32)| {
        let (x, y) = (x - half, y - half);
        let (across, along) = match turn {
            0 => (x, -y),
            1 => (y, x),
            2 => (x, y),
            _ => (y, -x),
        };
        (col * PARTS + across, depth * PARTS + along)
    };
    let (mut least, mut most) = (to, from);
    for at in outline.iter().map(slope) {
        if is_less(at, least) {
            least = at;
        }
        if is_less(most, at) {
            most = at;
        }
    }
    if is_less(least, from) {
        least = from;
    }
    if is_less(to, most) {
        most = to;
    }
    [least, most]
}

/// What is seen past the run of cells `hard` to see through between `start`
/// and `end`: the row behind it, or nothing. A pane takes its share of the
/// distance left.
fn beyond(row: &Row, hard: u8, start: Slope, end: Slope) -> Option<Row> {
    let here = row.depth * UNIT;
    let left = (row.reach - here).max(0) * i32::from(OPAQUE - hard) / i32::from(OPAQUE);
    (hard != OPAQUE).then_some(Row {
        depth: row.depth + 1,
        start,
        end,
        reach: if hard == 0 { row.reach } else { here + left },
    })
}

/// The first column whose middle half the row's start slope reaches (ties
/// up).
fn first_col(row: &Row) -> i32 {
    let (n, d) = row.start;
    (2 * row.depth * n + d).div_euclid(2 * d)
}

/// The last column the row's end slope reaches (ties down).
fn last_col(row: &Row) -> i32 {
    let (n, d) = row.end;
    -(d - 2 * row.depth * n).div_euclid(2 * d)
}

/// Whether the middle of column `col` is between the row's slopes: then the
/// viewer is seen from there too.
fn is_symmetric(row: &Row, col: i32) -> bool {
    let ((sn, sd), (en, ed)) = (row.start, row.end);
    col * sd >= row.depth * sn && col * ed <= row.depth * en
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: i32 = 6;

    /// Every cell fills its square.
    fn whole(_: i32, _: i32) -> Option<Outline> {
        None
    }

    fn at(seen: &[i32], x: i32, y: i32) -> i32 {
        seen[((y + R) * (2 * R + 1) + x + R) as usize]
    }

    #[test]
    fn everything_is_seen_in_the_open() {
        assert!(cast(R, |_, _| 0, whole)
            .iter()
            .all(|&r| r == (R + 1) * UNIT));
    }

    #[test]
    fn a_wall_is_seen_and_hides_what_is_behind_it() {
        let seen = cast(R, |x, y| if (x, y) == (2, 0) { OPAQUE } else { 0 }, whole);
        assert!(at(&seen, 2, 0) > 0);
        assert!((3..=R).all(|x| at(&seen, x, 0) == 0));
        assert!(at(&seen, 2, 1) > 0 && at(&seen, 3, 3) > 0 && at(&seen, -3, 0) > 0);
    }

    #[test]
    fn a_closed_room_shows_its_walls_and_corners_and_nothing_outside() {
        let seen = cast(
            R,
            |x, y| if x.abs().max(y.abs()) == 3 { OPAQUE } else { 0 },
            whole,
        );
        for y in -R..=R {
            for x in -R..=R {
                let inside = x.abs().max(y.abs()) <= 3;
                assert_eq!(at(&seen, x, y) > 0, inside, "({x}, {y})");
            }
        }
    }

    /// A clear cell that is seen could see the viewer: no one-way views.
    #[test]
    fn seeing_goes_both_ways() {
        let wall = |x: i32, y: i32| (x * 7 + y * 13 + x * y).rem_euclid(5) == 0;
        let from = |ox: i32, oy: i32| {
            cast(
                R,
                move |x, y| if wall(ox + x, oy + y) { OPAQUE } else { 0 },
                whole,
            )
        };
        let home = from(1, 1);
        for y in -R..=R {
            for x in -R..=R {
                if !wall(1 + x, 1 + y) {
                    let there = from(1 + x, 1 + y);
                    assert_eq!(at(&home, x, y) > 0, at(&there, -x, -y) > 0, "({x}, {y})");
                }
            }
        }
    }

    #[test]
    fn a_pane_shortens_sight_past_it_only() {
        let seen = cast(R, |x, _| if x == 2 { 153 } else { 0 }, whole);
        let full = (R + 1) * UNIT;
        assert_eq!(at(&seen, 2, 0), full, "the pane itself");
        assert_eq!(at(&seen, -4, 0), full);
        // Two fifths of the five tiles left past it.
        assert_eq!(at(&seen, 5, 0), 2 * UNIT + 5 * UNIT * 2 / 5);
    }

    #[test]
    fn sight_goes_on_past_the_open_part_of_a_cell() {
        use crate::game::world::{ShapeForm, TileShape};
        // A wall to the right with one cell of it, straight ahead, cut.
        let wall = |x: i32, _: i32| if x == 2 { OPAQUE } else { 0 };
        let see = |form, turn| {
            let shape = TileShape::new(form, turn, false);
            let outline = &shape.facts().outline[..];
            cast(R, wall, move |x, y| ((x, y) == (2, 0)).then_some(outline))
        };
        assert_eq!(at(&cast(R, wall, whole), 5, 0), 0);
        // Its low half: over it, not below it.
        let low = see(ShapeForm::Low, 0);
        assert!(at(&low, 5, 0) > 0 && at(&low, 6, -1) > 0);
        assert_eq!(at(&low, 6, 1), 0);
        // A slant is solid from side to side, whichever way it is cut.
        for turn in 0..4 {
            assert_eq!(at(&see(ShapeForm::Slant, turn), 5, 0), 0);
        }
        // Shaped but closed, it is as good as whole.
        let shut = cast(R, wall, |_, _| Some(&[(0, 0), (64, 0), (64, 64), (0, 64)]));
        assert_eq!(shut, cast(R, wall, whole));
    }
}
