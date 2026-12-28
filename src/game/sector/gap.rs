//! How clear of everything else a ship is: the drive needs a gap round it
//! (`drive_gap` in `sectors.ron`), wherever in the sector that is.

use crate::game::grid::{Grid, GridId, Grids, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::game::world::TileKind;

/// Whether every tile of the grids of `tree` (a ship and all docked to it)
/// is at least `gap` tiles, middle to middle, from every tile of any other
/// grid in its sector. Only tiles that are something count, on any level:
/// the space round a hull is not in the way.
pub(super) fn is_clear(grids: &Grids, tree: &[GridId], gap: u16) -> bool {
    let Some(ship) = tree.first() else {
        return false;
    };
    let ours: Vec<(i64, i64)> = tree
        .iter()
        .filter_map(|&id| grids.get(id))
        .flat_map(|g| {
            let edge = Hull::of(g).edge();
            edge.into_iter()
                .map(|(x, y)| g.transform.to_parent(middle(x), middle(y)))
        })
        .collect();
    grids
        .in_sector(grids.sector_of(*ship))
        .filter(|other| !tree.contains(&other.id))
        .all(|other| {
            let hull = Hull::of(other);
            ours.iter().all(|&(x, y)| {
                let (x, y) = other.transform.from_parent(x, y);
                !hull.is_near((x, y), i64::from(gap))
            })
        })
}

/// A grid near a ship, as measured from what is left of both.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Near {
    pub id: GridId,
    /// Between the nearest two of their tiles, middle to middle, in tiles
    /// rounded down.
    pub distance: u32,
    /// Whether that is too near for the drive, by the same rule as
    /// [`is_clear`].
    pub blocks: bool,
    /// The middle of its tiles in the sector.
    pub middle: (i64, i64),
}

/// The grids round those of `tree`, nearest first, and the middle of the
/// first of `tree`. A grid with no tile left is not there.
pub(crate) fn nearby(grids: &Grids, tree: &[GridId], gap: u16) -> (Vec<Near>, (i64, i64)) {
    let hulls = tree.iter().filter_map(|&id| grids.get(id));
    let hulls: Vec<_> = hulls.map(|g| (g, Hull::of(g))).collect();
    let Some((ship, hull)) = hulls.first() else {
        return (Vec::new(), (0, 0));
    };
    let here = hull
        .middle(ship)
        .unwrap_or((ship.transform.x, ship.transform.y));
    let ours: Vec<(i64, i64)> = (hulls.iter())
        .flat_map(|(g, hull)| {
            let edge = hull.edge().into_iter();
            edge.map(|(x, y)| g.transform.to_parent(middle(x), middle(y)))
        })
        .collect();
    let others = grids
        .in_sector(ship.sector)
        .filter(|g| !tree.contains(&g.id));
    let mut found: Vec<Near> = others
        .filter_map(|other| {
            let hull = Hull::of(other);
            let theirs: Vec<_> = (hull.edge().into_iter())
                .map(|(x, y)| (middle(x) as f64, middle(y) as f64))
                .collect();
            // Exact while near: these are whole numbers.
            let nearest = ours.iter().map(|&(x, y)| {
                let (x, y) = other.transform.from_parent(x, y);
                let (x, y) = (x as f64, y as f64);
                (theirs.iter()).fold(f64::MAX, |near, t| {
                    near.min((t.0 - x) * (t.0 - x) + (t.1 - y) * (t.1 - y))
                })
            });
            let nearest = nearest.fold(f64::MAX, f64::min);
            Some(Near {
                id: other.id,
                distance: (nearest.sqrt() / TILE as f64) as u32,
                blocks: nearest < (f64::from(gap) * TILE as f64).powi(2),
                middle: hull.middle(other)?,
            })
        })
        .collect();
    found.sort_by_key(|n| (n.distance, n.id));
    (found, here)
}

/// The middle of tile `v` along one axis.
fn middle(v: i64) -> i64 {
    v * TILE + TILE / 2
}

/// The tiles of a grid that are something on any of its levels.
struct Hull {
    width: i64,
    height: i64,
    solid: Vec<bool>,
    /// The first and last such column and row, both included; `None` with
    /// no tile at all.
    bounds: Option<(i64, i64, i64, i64)>,
}

impl Hull {
    fn of(grid: &Grid) -> Self {
        let mut hull = Self {
            width: 0,
            height: 0,
            solid: Vec::new(),
            bounds: None,
        };
        for (_, level) in grid.levels.iter() {
            let map = &level.tile_map;
            hull.width = i64::from(map.width());
            hull.height = i64::from(map.height());
            let cells = map.cells().0;
            hull.solid.resize(cells.len(), false);
            for (is, &kind) in hull.solid.iter_mut().zip(cells) {
                *is |= !matches!(kind, TileKind::Space | TileKind::Open);
            }
        }
        for i in (0i64..).take(hull.solid.len()) {
            if hull.solid[i as usize] {
                let (x, y) = (i % hull.width, i / hull.width);
                let (l, t, r, b) = hull.bounds.unwrap_or((x, y, x, y));
                hull.bounds = Some((l.min(x), t.min(y), r.max(x), b.max(y)));
            }
        }
        hull
    }

    /// The middle of the box round its tiles, in the sector `grid` is in.
    fn middle(&self, grid: &Grid) -> Option<(i64, i64)> {
        let (left, top, right, bottom) = self.bounds?;
        let half = |a: i64, b: i64| (a + b + 1) * TILE / 2;
        Some(
            grid.transform
                .to_parent(half(left, right), half(top, bottom)),
        )
    }

    fn at(&self, x: i64, y: i64) -> bool {
        (0..self.width).contains(&x)
            && (0..self.height).contains(&y)
            && self.solid[(y * self.width + x) as usize]
    }

    /// Its tiles with a side open: the nearest to anything outside is
    /// always one of these.
    fn edge(&self) -> Vec<(i64, i64)> {
        let sides = [(0, -1), (1, 0), (0, 1), (-1, 0)];
        let open = |x: i64, y: i64| sides.iter().any(|(dx, dy)| !self.at(x + dx, y + dy));
        (0..self.height)
            .flat_map(|y| (0..self.width).map(move |x| (x, y)))
            .filter(|&(x, y)| self.at(x, y) && open(x, y))
            .collect()
    }

    /// Whether the middle of any of its tiles is nearer than `gap` tiles to
    /// the point `(px, py)` of its own space.
    fn is_near(&self, (px, py): (i64, i64), gap: i64) -> bool {
        let Some((left, top, right, bottom)) = self.bounds else {
            return false;
        };
        let reach = i128::from(gap * TILE).pow(2);
        // Only the tiles its square round the point covers.
        let span = |p: i64, from: i64, to: i64| {
            let at = p.div_euclid(TILE);
            (at - gap - 1).max(from)..=(at + gap + 1).min(to)
        };
        span(py, top, bottom).any(|y| {
            let dy = i128::from(middle(y) - py).pow(2);
            dy < reach
                && span(px, left, right)
                    .any(|x| self.at(x, y) && i128::from(middle(x) - px).pow(2) + dy < reach)
        })
    }
}
