//! How far two tile squares overlap, in integer maths.
//!
//! Both squares are one tile across. One sits square in the other grid's
//! frame; the moving one is turned by the angle between the two grids. By
//! the separating axis test, two squares overlap only if they overlap along
//! all four of their edge directions; the overlap's depth is the least of
//! the four. Sines and cosines are 2.30 fixed point from
//! [`crate::game::trig`], products in `i128`, so every machine gets the
//! same bits.
//!
//! A tile that something fills only part of is tested by what is solid of it
//! ([`super::shaped`]).

use super::shaped::shaped_overlap;
use super::{Collides, SolidLevel, CONTACT_SLACK, HALF_TILE};
use crate::game::grid::{GridTransform, TRANSFORM_UNITS_PER_TILE};
use crate::game::trig::{cos_q30, sin_q30};
use crate::game::world::TileMap;

const UNIT: i64 = TRANSFORM_UNITS_PER_TILE;

/// A turn between two grids, with what the overlap test needs of it.
#[derive(Debug, Clone, Copy)]
pub struct Turn {
    cos: i128,
    sin: i128,
    /// Half the width of a turned tile along an unturned axis (and of an
    /// unturned tile along a turned one): half a tile times
    /// `|cos| + |sin|`.
    reach: i64,
}

impl Turn {
    /// The turn `angle` (binary angle, clockwise).
    pub fn new(angle: u16) -> Turn {
        let (cos, sin) = (i128::from(cos_q30(angle)), i128::from(sin_q30(angle)));
        let reach = (i128::from(HALF_TILE) * (cos.abs() + sin.abs())) >> 30;
        Turn {
            cos,
            sin,
            reach: reach as i64,
        }
    }

    /// `(x, y)` turned by it.
    pub(super) fn turned(&self, (x, y): (i64, i64)) -> (i64, i64) {
        let (x, y) = (i128::from(x), i128::from(y));
        let on = |v: i128| (v >> 30) as i64;
        (
            on(x * self.cos - y * self.sin),
            on(x * self.sin + y * self.cos),
        )
    }
}

/// How far a moving tile overlaps a square one, `(dx, dy)` being the
/// moving tile's centre minus the square one's, in 1/65536 tiles: 0 when
/// they are apart or only touch (within [`CONTACT_SLACK`]).
pub fn square_overlap(turn: &Turn, dx: i64, dy: i64) -> i64 {
    let limit = HALF_TILE + turn.reach;
    let (x, y) = (i128::from(dx), i128::from(dy));
    let along = ((x * turn.cos + y * turn.sin) >> 30) as i64;
    let across = ((y * turn.cos - x * turn.sin) >> 30) as i64;
    let depth = [dx, dy, along, across]
        .into_iter()
        .map(|d| limit - d.abs())
        .min()
        .unwrap_or(0);
    if depth > CONTACT_SLACK {
        depth
    } else {
        0
    }
}

/// How deep the colliding tiles of `solid` overlap those of `other`, with
/// `rel` the moving grid's transform in the other grid's frame. Calls
/// `on_pair(moving tile, other tile)` for each colliding pair.
pub(crate) fn level_overlap(
    solid: &SolidLevel,
    rel: &GridTransform,
    other: &TileMap,
    collides: &Collides,
    mut on_pair: impl FnMut((u16, u16), (u16, u16)),
) -> i128 {
    if !boxes_meet(solid.size, rel, other) {
        return 0;
    }
    let turn = Turn::new(rel.angle);
    let (ow, oh) = (i64::from(other.width()), i64::from(other.height()));
    let mut depth = 0i128;
    for &((mx, my), shape) in &solid.tiles {
        let (cx, cy) = rel.to_parent(
            i64::from(mx) * UNIT + HALF_TILE,
            i64::from(my) * UNIT + HALF_TILE,
        );
        // The other grid's tiles whose centres are near enough to touch.
        let near = |c: i64, len: i64| {
            let lo = (c - turn.reach - UNIT).div_euclid(UNIT).max(0);
            let hi = (c + turn.reach).div_euclid(UNIT).min(len - 1);
            lo..=hi
        };
        for oy in near(cy, oh) {
            for ox in near(cx, ow) {
                let (ox, oy) = (ox as u16, oy as u16);
                if !other.tile(ox, oy).is_some_and(|k| collides[k as usize]) {
                    continue;
                }
                let (dx, dy) = (
                    cx - (i64::from(ox) * UNIT + HALF_TILE),
                    cy - (i64::from(oy) * UNIT + HALF_TILE),
                );
                // What fills only part of its square reaches no farther.
                let d = match square_overlap(&turn, dx, dy) {
                    0 => 0,
                    whole => match (shape, other.shape(ox, oy)) {
                        (None, None) => whole,
                        shapes => shaped_overlap(&turn, (dx, dy), shapes),
                    },
                };
                if d > 0 {
                    depth += i128::from(d);
                    on_pair((mx, my), (ox, oy));
                }
            }
        }
    }
    depth
}

/// Whether a `size` map posed at `rel` reaches the other map's rectangle
/// at all (a bounding-box test, before any tile is read).
fn boxes_meet(size: (u16, u16), rel: &GridTransform, other: &TileMap) -> bool {
    let (w, h) = (i64::from(size.0) * UNIT, i64::from(size.1) * UNIT);
    let corners = [(0, 0), (w, 0), (0, h), (w, h)].map(|(x, y)| rel.to_parent(x, y));
    let min_x = corners.iter().map(|c| c.0).min().unwrap_or(0);
    let max_x = corners.iter().map(|c| c.0).max().unwrap_or(0);
    let min_y = corners.iter().map(|c| c.1).min().unwrap_or(0);
    let max_y = corners.iter().map(|c| c.1).max().unwrap_or(0);
    let (ow, oh) = (
        i64::from(other.width()) * UNIT,
        i64::from(other.height()) * UNIT,
    );
    max_x > 0 && max_y > 0 && min_x < ow && min_y < oh
}
