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
