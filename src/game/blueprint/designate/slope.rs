//! Walls and windows dragged out at a slant: which pieces make a sloping
//! run as thick as a straight one, airtight and with a whole tile at each
//! end for the next run to go on from.
//!
//! A run is worked out rising to the right, `along` tiles right and `up`
//! tiles up, then mirrored to go the way it was dragged.

use crate::game::construction::SiteAction;
use crate::game::defs::Defs;
use crate::game::world::{Position, ShapeForm, TileShape};

/// A tile of a run: how far right and how far up from its start, and its
/// shape.
type Piece = ((i32, i32), Option<TileShape>);

/// How a drag runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slope {
    /// Along a row or a column.
    Straight,
    /// One tile up for one along.
    Steep,
    /// One tile up for two along.
    Gentle,
}

/// The slope nearest to `up` tiles for `along` tiles (at least as many).
fn slope_of(along: i32, up: i32) -> Slope {
    match (along, up) {
        (_, up) if up * 4 <= along => Slope::Straight,
        (along, up) if up * 4 <= along * 3 => Slope::Gentle,
        _ => Slope::Steep,
    }
}

/// The run nearest to a drag of `along` tiles right and `up` up.
fn pieces(along: i32, up: i32) -> Vec<Piece> {
    let shape = |form, turn| Some(TileShape::new(form, turn, false));
    let mut out = vec![((0, 0), None)];
    match slope_of(along, up) {
        Slope::Straight => out.extend((1..=along).map(|i| ((i, 0), None))),
        Slope::Steep => {
            // Solid at the upper left under the line, at the lower right over it.
            for i in 1..=along {
                out.push(((i, i - 1), shape(ShapeForm::Slant, 1)));
                let over = shape(ShapeForm::Slant, 3).filter(|_| i < along);
                out.push(((i, i), over));
            }
        }
        Slope::Gentle => {
            let steps = (along / 2).max(1);
            for i in 0..steps {
                let x = 2 * i + 1;
                out.push(((x, i), shape(ShapeForm::High, 2)));
                out.push(((x, i + 1), shape(ShapeForm::Low, 0)));
                out.push(((x + 1, i), shape(ShapeForm::Low, 2)));
                out.push(((x + 1, i + 1), shape(ShapeForm::High, 0)));
            }
            out.push(((2 * steps + 1, steps), None));
        }
    }
    out
}

/// The tiles of a run of `action`, which takes shapes, from `start` towards
/// `end`, each with the piece to build there. Those off the map's top and
/// left are left out.
pub fn sloped(
    defs: &Defs,
    start: Position,
    end: Position,
    action: SiteAction,
) -> Vec<(Position, SiteAction)> {
    let (dx, dy) = (
        i32::from(end.x) - i32::from(start.x),
        i32::from(end.y) - i32::from(start.y),
    );
    let level = dx.abs() >= dy.abs();
    let (along, up) = match level {
        true => (dx.abs(), dy.abs()),
        false => (dy.abs(), dx.abs()),
    };
    let placed = |((right, high), shape): Piece| {
        // Up is toward y 0.
        let (mut x, mut y, mut shape) = (right, -high, shape);
        let mut mirror = |turns| shape = shape.map(|s| s.mirrored().turned(turns));
        if !level {
            (x, y) = (y, x);
            mirror(3);
        }
        // Now it goes right and up, or left and down.
        if level == (dx < 0) {
            x = -x;
            mirror(0);
        }
        if level == (dy > 0) {
            y = -y;
            mirror(2);
        }
        let x = u16::try_from(i32::from(start.x) + x).ok()?;
        let y = u16::try_from(i32::from(start.y) + y).ok()?;
        Some((start.with_xy(x, y), action.in_shape(defs, shape)))
    };
    pieces(along, up).into_iter().filter_map(placed).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::atmosphere::air_passes;
    use crate::game::construction::Structure;
    use crate::game::world::{TileKind, TileMap, BESIDE};

    fn run(to: (u16, u16)) -> Vec<(Position, SiteAction)> {
        let wall = SiteAction::Build(Structure::Wall);
        let (from, to) = (Position::primary(20, 20), Position::primary(to.0, to.1));
        sloped(Defs::builtin(), from, to, wall)
    }

    /// Every tile that air from `(x, y)` gets to.
    fn reached(map: &TileMap, from: (u16, u16)) -> Vec<bool> {
        let (w, h) = (map.width() as u16, map.height() as u16);
        let mut seen = vec![false; usize::from(w) * usize::from(h)];
        let mut open = vec![from];
        while let Some((x, y)) = open.pop() {
            let at = usize::from(y) * usize::from(w) + usize::from(x);
            if std::mem::replace(&mut seen[at], true) {
                continue;
            }
            for (side, (dx, dy)) in BESIDE.into_iter().enumerate() {
                let to = (x.wrapping_add_signed(dx), y.wrapping_add_signed(dy));
                let full = map.is_blocked(to.0, to.1) && map.shape(to.0, to.1).is_none();
                if to.0 < w && to.1 < h && !full && air_passes(map, x, y, side) {
                    open.push(to);
                }
            }
        }
        seen
    }

    #[test]
    fn a_drag_goes_the_way_it_is_nearest_to() {
        assert_eq!(slope_of(8, 2), Slope::Straight);
        assert_eq!(slope_of(8, 4), Slope::Gentle);
        assert_eq!(slope_of(8, 7), Slope::Steep);
        let straight = run((26, 21));
        assert_eq!(straight.len(), 7);
        assert!(straight
            .iter()
            .all(|(at, a)| at.y == 20 && a.shape().is_none()));
        assert_eq!(run((20, 20)).len(), 1);
    }

    /// Whichever way it is dragged, a slanting run begins and ends in a
    /// whole tile and lets no air by, not even at its joints.
    #[test]
    fn a_slanting_run_is_airtight_every_way() {
        for (dx, dy) in [(9, 9), (9, 4), (4, 9), (5, 5), (7, 3)] {
            for (sx, sy) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let to = ((20 + dx * sx) as u16, (20 + dy * sy) as u16);
                let run = run(to);
                let ends = [run[0], *run.last().unwrap()];
                assert!(ends.iter().all(|(_, a)| a.shape().is_none()));
                assert_eq!((run[0].0.x, run[0].0.y), (20, 20));
                let end = ends[1].0;
                assert!(
                    end.x.abs_diff(to.0) <= 1 && end.y.abs_diff(to.1) <= 1,
                    "{to:?}"
                );
                let mut map = TileMap::new(41, 41);
                let mut wall = |x: u16, y: u16, shape| {
                    map.set_tile(x, y, TileKind::Wall).unwrap();
                    map.set_shape(x, y, shape).unwrap();
                };
                for (at, piece) in &run {
                    wall(at.x, at.y, piece.shape());
                }
                // Straight on from both ends to the map's edges.
                let left = run[0].0.x < end.x;
                let (a, b) = if left { (20, end.y) } else { (end.y, 20) };
                let (first, last) = (end.x.min(20), end.x.max(20));
                (0..first).for_each(|x| wall(x, a, None));
                (last + 1..41).for_each(|x| wall(x, b, None));
                let above = reached(&map, (0, 0));
                assert!(!above[40 * 41], "{to:?} leaks");
                assert!(above[40], "it goes all along it");
            }
        }
    }
}
