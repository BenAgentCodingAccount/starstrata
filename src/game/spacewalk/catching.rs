//! What someone adrift runs into: the first hull within reach along a tick's
//! way.
//!
//! The way is followed as each grid sees it, from where the grid was before
//! the tick to where it is now, in steps shorter than a tile. So neither a
//! fast body nor a fast or turning ship ever skips over the other.

use super::drift::Drifting;
use super::{can_stay, holds};
use crate::game::defs::Defs;
use crate::game::grid::{Grid, GridId, Grids, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::game::guns::surface::is_within;
use crate::game::world::{Position, TileKind};

/// The most steps a tick's way is followed in.
const MOST_STEPS: i64 = 256;

/// How far round where they strike a hull they find a hold, in tiles.
const REACH: i64 = 2;

/// What someone met on their way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Met {
    /// A Space tile where they hold on to the hull.
    Hold(Position),
    /// Structure with no hold near: they stop short of it, at a point of
    /// the sector, and move as it does.
    Hull {
        at: (i64, i64),
        velocity: (i64, i64),
    },
}

/// What a point of a grid is to someone adrift.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Spot {
    /// Out of reach of the hull.
    Clear,
    /// Within reach of it.
    Reach,
    /// Past what a wall fills of its tile, where nobody can stay.
    Beside,
    /// In the structure, or something standing outside on it.
    Solid,
}

/// The first thing `body` meets going from `from` to `to` this tick, the
/// lowest grid id of those met at once. Notes when they are clear of the
/// grid they left.
///
/// That grid does not catch them until then, or until their wait is over.
/// Nor does any other for the first half of the wait, or two hulls side by
/// side would hand them back and forth for ever. Structure always stops
/// them.
pub(super) fn along(
    defs: &Defs,
    grids: &Grids,
    body: &mut Drifting,
    from: (i64, i64),
    to: (i64, i64),
) -> Option<Met> {
    let wait = body.left_grid.map_or(0, |(_, wait)| wait);
    let letting_go = wait > defs.spacewalk.regrab_cooldown_ticks / 2;
    let left = body.left_grid.map(|(id, _)| id);
    let mut first: Option<(i64, GridId, Met)> = None;
    for grid in grids.in_sector(body.sector) {
        let is_left = left == Some(grid.id);
        let z = body.z.checked_sub(grid.transform.level);
        let Some(z) = z.filter(|&z| grid.levels.contains(z)) else {
            body.left_cleared |= is_left;
            continue;
        };
        let start = grid.previous_transform.from_parent(from.0, from.1);
        let end = grid.transform.from_parent(to.0, to.1);
        let (dx, dy) = (end.0 - start.0, end.1 - start.1);
        let steps = (dx.abs().max(dy.abs()) / (TILE / 2) + 1).min(MOST_STEPS);
        // Someone built over is let out.
        let inside = spot(defs, grid, z, tile_of(start), start) == Spot::Solid;
        let mut before = start;
        for k in 1..=steps {
            let point = (start.0 + dx * k / steps, start.1 + dy * k / steps);
            let tile = tile_of(point);
            let here = spot(defs, grid, z, tile, point);
            body.left_cleared |= is_left && here == Spot::Clear;
            let waits = match is_left {
                true => !body.left_cleared && wait > 0,
                false => letting_go,
            };
            let met = match here {
                Spot::Reach if !waits => hold_near(defs, grids, grid, z, tile, 0),
                Spot::Beside if !waits => hold_near(defs, grids, grid, z, tile, REACH),
                Spot::Solid if !inside => {
                    let hold = hold_near(defs, grids, grid, z, tile, REACH);
                    Some(hold.unwrap_or(Met::Hull {
                        at: grid.transform.to_parent(before.0, before.1),
                        velocity: motion(grid, before),
                    }))
                }
                _ => None,
            };
            if let Some(met) = met {
                let share = k * 65536 / steps;
                if first.is_none_or(|(at, id, _)| (share, grid.id) < (at, id)) {
                    first = Some((share, grid.id, met));
                }
                break;
            }
            before = point;
        }
    }
    first.map(|(.., met)| met)
}

/// How far the point `at` of `grid` (its own tile space) moved this tick.
pub(super) fn motion(grid: &Grid, at: (i64, i64)) -> (i64, i64) {
    let was = grid.previous_transform.to_parent(at.0, at.1);
    let is = grid.transform.to_parent(at.0, at.1);
    (is.0 - was.0, is.1 - was.1)
}

fn tile_of(point: (i64, i64)) -> (i64, i64) {
    (point.0.div_euclid(TILE), point.1.div_euclid(TILE))
}

/// What tile `(x, y)` of level `z` of `grid` is, off the map too, to someone
/// at `point` in it.
fn spot(defs: &Defs, grid: &Grid, z: i16, (x, y): (i64, i64), point: (i64, i64)) -> Spot {
    let (Some(level), Ok(x), Ok(y)) = (grid.level(z), u16::try_from(x), u16::try_from(y)) else {
        return Spot::Clear;
    };
    let map = &level.tile_map;
    match map.tile(x, y) {
        None => Spot::Clear,
        Some(TileKind::Space) if level.blocked_by_object(x, y) => Spot::Solid,
        Some(TileKind::Space) if holds(defs, map, x, y) => Spot::Reach,
        Some(kind) if defs.tile(kind).collides => {
            let open = map.shape(x, y).is_some_and(|shape| {
                let within = (point.0.rem_euclid(TILE), point.1.rem_euclid(TILE));
                !is_within(&shape.facts().outline, within)
            });
            if open {
                Spot::Beside
            } else {
                Spot::Solid
            }
        }
        Some(_) => Spot::Clear,
    }
}

/// The nearest tile within `reach` of `(x, y)` where someone can stay.
fn hold_near(
    defs: &Defs,
    grids: &Grids,
    grid: &Grid,
    z: i16,
    (x, y): (i64, i64),
    reach: i64,
) -> Option<Met> {
    let round = (-reach..=reach).flat_map(|dy| (-reach..=reach).map(move |dx| (dx, dy)));
    round
        .filter_map(|(dx, dy)| {
            let (tx, ty) = (u16::try_from(x + dx).ok()?, u16::try_from(y + dy).ok()?);
            let at = Position::new(grid.id, tx, ty, z);
            can_stay(grids, defs, at).then_some((dx * dx + dy * dy, dy, dx, at))
        })
        .min_by_key(|&(far, dy, dx, _)| (far, dy, dx))
        .map(|(.., at)| Met::Hold(at))
}
