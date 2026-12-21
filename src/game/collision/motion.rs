//! Moving flown grids without passing through others: each dock tree that
//! moves this tick goes from its pose to its target in sub-steps and stops
//! at contact.
//!
//! - Trees move one at a time, by their root's id, each against where the
//!   others already are this tick (AGENTS.md Rule 4: a fixed order).
//! - A move takes `min(8, ceil(largest corner move / 0.25 tile))` even
//!   sub-steps of the root's transform (thrust and turn together, as
//!   [`GridTransform::lerp`] blends them), never fewer than one.
//! - A step is blocked when it would overlap deeper than the step before
//!   (see the module docs of [`crate::game::collision`]). The gap between
//!   the last clear step and the blocked one is then halved
//!   [`REFINE_STEPS`] times, so the tree stops within a few thousandths of
//!   a tile of contact.

use super::{overlap_at, solid_levels, Collides, Contact, TileImpact};
use crate::game::grid::{GridId, GridTransform, GridVelocity, Grids, TRANSFORM_UNITS_PER_TILE};
use crate::game::trig::angle_delta;

/// Most sub-steps in one move.
pub const MAX_SUB_STEPS: i64 = 8;

/// How many times the gap before a contact is halved.
pub const REFINE_STEPS: u32 = 8;

/// Blend fraction of a whole move (see [`GridTransform::lerp`]).
const WHOLE: u32 = 65536;

/// What moving one tree did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flown {
    /// The tree's root.
    pub root: GridId,
    /// Where the root ended up.
    pub to: GridTransform,
    /// The tiles that met when it was stopped (empty when it was not).
    pub contacts: Vec<Contact>,
}

/// Move every grid with a velocity by it, stopping each tree at contact.
/// Only roots of dock trees carry a velocity (flight gives none to docked
/// grids). Each root's velocity becomes how far it really moved; docked
/// transforms are rebuilt after each move. Returns the impacts, two per
/// contact (one per tile), and every tree that was stopped.
pub fn fly(grids: &mut Grids, collides: &Collides) -> (Vec<TileImpact>, Vec<Flown>) {
    let wanted: Vec<(GridId, GridVelocity)> = grids
        .iter()
        .filter(|g| g.velocity != GridVelocity::default())
        .map(|g| (g.id, g.velocity))
        .collect();
    let mut impacts = Vec::new();
    let mut stopped = Vec::new();
    for &(root, v) in &wanted {
        let Some(from) = grids.get(root).map(|g| g.transform) else {
            continue;
        };
        let target = GridTransform {
            x: from.x + v.x,
            y: from.y + v.y,
            angle: from.angle.wrapping_add(v.angle as u16),
            level: from.level,
        };
        let flown = move_tree(grids, root, target, collides);
        if let Some(grid) = grids.get_mut(root) {
            grid.transform = flown.to;
            grid.velocity = GridVelocity {
                x: flown.to.x - from.x,
                y: flown.to.y - from.y,
                angle: angle_delta(from.angle, flown.to.angle),
            };
        }
        crate::game::dock::update_transforms(grids);
        if flown.contacts.is_empty() {
            continue;
        }
        for c in &flown.contacts {
            let other_root = grids.docks.root(c.other.grid);
            let ov = wanted
                .iter()
                .find(|(id, _)| *id == other_root)
                .map_or(GridVelocity::default(), |(_, v)| *v);
            let strength = closing_speed(v, ov);
            for at in [c.moving, c.other] {
                impacts.push(TileImpact { at, strength });
            }
        }
        stopped.push(flown);
    }
    (impacts, stopped)
}

/// How fast two velocities close, in 1/65536 tiles per tick (turning not
/// counted).
fn closing_speed(a: GridVelocity, b: GridVelocity) -> u32 {
    let (dx, dy) = (i128::from(a.x - b.x), i128::from(a.y - b.y));
    let squared = (dx * dx + dy * dy) as u128;
    u32::try_from(squared.isqrt()).unwrap_or(u32::MAX)
}

/// Move the tree rooted at `root` toward `target`, stopping at contact.
pub fn move_tree(grids: &Grids, root: GridId, target: GridTransform, collides: &Collides) -> Flown {
    let tree = grids.docks.tree(root);
    let sector = grids.sector_of(root);
    let from = grids.get(root).map_or(target, |g| g.transform);
    let solids = solid_levels(grids, &tree, collides);
    let depth =
        |pose: &GridTransform| overlap_at(grids, sector, &tree, &solids, pose, collides, None);
    let pose = |t: u32| from.lerp(&target, t);

    let steps = sub_steps(grids, &tree, &from, &target);
    let (mut lo, mut lo_depth) = (0u32, depth(&from));
    for k in 1..=steps {
        let t = (u64::from(WHOLE) * k as u64 / steps as u64) as u32;
        let d = depth(&pose(t));
        if d <= lo_depth {
            (lo, lo_depth) = (t, d);
            continue;
        }
        // Blocked: close in on the contact between `lo` and `t`.
        let mut hi = t;
        for _ in 0..REFINE_STEPS {
            let mid = lo + (hi - lo) / 2;
            if mid == lo {
                break;
            }
            let d = depth(&pose(mid));
            if d <= lo_depth {
                (lo, lo_depth) = (mid, d);
            } else {
                hi = mid;
            }
        }
        let mut contacts = Vec::new();
        overlap_at(
            grids,
            sector,
            &tree,
            &solids,
            &pose(hi),
            collides,
            Some(&mut contacts),
        );
        return Flown {
            root,
            to: pose(lo),
            contacts,
        };
    }
    Flown {
        root,
        to: target,
        contacts: Vec::new(),
    }
}

/// `min(8, ceil(largest corner move / 0.25 tile))`, at least 1: how many
/// sub-steps a move from `from` to `to` (of the tree's root) needs. Corner
/// moves are measured as `|dx| + |dy|`, which never undercounts.
fn sub_steps(grids: &Grids, tree: &[GridId], from: &GridTransform, to: &GridTransform) -> i64 {
    let quarter = TRANSFORM_UNITS_PER_TILE / 4;
    let mut largest = 0i64;
    for &id in tree {
        let Some(grid) = grids.get(id) else { continue };
        let (w, h) = grid.levels.size();
        let (w, h) = (
            i64::from(w) * TRANSFORM_UNITS_PER_TILE,
            i64::from(h) * TRANSFORM_UNITS_PER_TILE,
        );
        let a = crate::game::dock::pose_under_root(grids, id, from);
        let b = crate::game::dock::pose_under_root(grids, id, to);
        for (x, y) in [(0, 0), (w, 0), (0, h), (w, h)] {
            let (ax, ay) = a.to_parent(x, y);
            let (bx, by) = b.to_parent(x, y);
            largest = largest.max((ax - bx).abs() + (ay - by).abs());
        }
    }
    ((largest + quarter - 1) / quarter).clamp(1, MAX_SUB_STEPS)
}
