//! Shadowcasting: which cells round the viewer are in line of sight, and
//! how far sight carries towards each.
//!
//! Symmetric shadowcasting in four quadrants, with whole-number slopes, so
//! the same surroundings always give the same answer. Each row of a
//! quadrant is split into runs of cells equally hard to see through: an
//! opaque run ends sight there, a pane lets it go on but not as far.

/// Distances are in sixteenths of a tile.
pub const UNIT: i32 = 16;
/// A cell nothing is seen through.
pub const OPAQUE: u8 = crate::game::sight::OPAQUE;

/// A slope as `(across, along)`, `along` above 0.
type Slope = (i32, i32);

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
pub fn cast(radius: i32, opacity: impl Fn(i32, i32) -> u8) -> Vec<i32> {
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
        while let Some(row) = rows.pop() {
            if row.depth > radius {
                continue;
            }
            let mut start = row.start;
            let mut last = None;
            for col in first_col(&row)..=last_col(&row) {
                let (dx, dy) = place(row.depth, col);
                let hard = opacity(dx, dy);
                if hard > 0 || is_symmetric(&row, col) {
                    let cell = &mut seen[((dy + radius) * side + dx + radius) as usize];
                    *cell = row.reach.max(*cell);
                }
                if let Some(before) = last.filter(|&before| before != hard) {
                    let edge = (2 * col - 1, 2 * row.depth);
                    rows.extend(beyond(&row, before, start, edge));
                    start = edge;
                }
                last = Some(hard);
            }
            if let Some(hard) = last {
                rows.extend(beyond(&row, hard, start, row.end));
            }
        }
    }
    seen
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

    fn at(seen: &[i32], x: i32, y: i32) -> i32 {
        seen[((y + R) * (2 * R + 1) + x + R) as usize]
    }

    #[test]
    fn everything_is_seen_in_the_open() {
        assert!(cast(R, |_, _| 0).iter().all(|&r| r == (R + 1) * UNIT));
    }

    #[test]
    fn a_wall_is_seen_and_hides_what_is_behind_it() {
        let seen = cast(R, |x, y| if (x, y) == (2, 0) { OPAQUE } else { 0 });
        assert!(at(&seen, 2, 0) > 0);
        assert!((3..=R).all(|x| at(&seen, x, 0) == 0));
        assert!(at(&seen, 2, 1) > 0 && at(&seen, 3, 3) > 0 && at(&seen, -3, 0) > 0);
    }

    #[test]
    fn a_closed_room_shows_its_walls_and_corners_and_nothing_outside() {
        let seen = cast(R, |x, y| if x.abs().max(y.abs()) == 3 { OPAQUE } else { 0 });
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
        let from =
            |ox: i32, oy: i32| cast(R, move |x, y| if wall(ox + x, oy + y) { OPAQUE } else { 0 });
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
        let seen = cast(R, |x, _| if x == 2 { 153 } else { 0 });
        let full = (R + 1) * UNIT;
        assert_eq!(at(&seen, 2, 0), full, "the pane itself");
        assert_eq!(at(&seen, -4, 0), full);
        // Two fifths of the five tiles left past it.
        assert_eq!(at(&seen, 5, 0), 2 * UNIT + 5 * UNIT * 2 / 5);
    }
}
