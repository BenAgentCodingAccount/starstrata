//! The straight line a stone flies along, and what of the hull is first in it.

use bevy_ecs::world::World;

use crate::game::defs::Defs;
use crate::game::grid::{Grid, GridId, Grids, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::game::guns::path::Path;
use crate::game::guns::trace::{self, ShotTrace};
use crate::game::guns::{ShotEnd, Weapon};
use crate::game::heading::Heading;
use crate::game::world::{Position, TileKind, TileMap};

/// How far out other hulls are looked for that are in the way, and the length
/// of the streak a stone draws, in tiles.
const FAR: i64 = 40;

/// A line of tiles over a grid's level, flown along from beyond its edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Lane {
    pub grid: GridId,
    pub z: i16,
    pub way: Heading,
    /// Its column, flying north or south, else its row.
    pub at: u16,
}

/// Every lane that meets something of `grid` that can break, by level, way
/// and place.
pub(super) fn all(defs: &Defs, grid: &Grid) -> Vec<Lane> {
    let mut out = Vec::new();
    for (z, level) in grid.levels.iter() {
        let map = &level.tile_map;
        for way in Heading::ALL {
            let across = if way.dx() == 0 {
                map.width()
            } else {
                map.height()
            };
            let lanes = (0..across).map(|at| Lane {
                grid: grid.id,
                z,
                way,
                at,
            });
            out.extend(lanes.filter(|l| l.first(defs, map).is_some()));
        }
    }
    out
}

impl Lane {
    /// The first tile it meets that can break, in the middle of the lane.
    /// What can't, floors open to space and lattices, it flies over, and
    /// past the open part of a wall that does not fill its tile.
    fn first(&self, defs: &Defs, map: &TileMap) -> Option<Position> {
        let long = if self.way.dx() == 0 {
            map.height()
        } else {
            map.width()
        };
        let on = |step: u16| {
            let far = long - 1 - step;
            let (x, y) = match self.way {
                Heading::S => (self.at, step),
                Heading::N => (self.at, far),
                Heading::E => (step, self.at),
                Heading::W => (far, self.at),
            };
            Position::new(self.grid, x, y, self.z)
        };
        let mut tiles = (0..long).map(on);
        tiles.find(|at| {
            defs.toughness_at(map, at.x, at.y).is_some() && surface(map, *at, self.way).is_some()
        })
    }

    /// What a stone in it hits: the first thing, unless another craft is in
    /// the way.
    pub fn target(&self, defs: &Defs, grids: &Grids) -> Option<Position> {
        let map = &grids.get(self.grid)?.level(self.z)?.tile_map;
        let at = self.first(defs, map)?;
        (!is_shaded(grids, at, self.way)).then_some(at)
    }
}

/// Where what flies `way` through the middle of `at` meets what is solid of
/// it, in the tiles of its level; `None` when it passes.
fn surface(map: &TileMap, at: Position, way: Heading) -> Option<(i64, i64)> {
    let path = Path {
        a: before(at, way, 1),
        b: before(at, way, -1),
    };
    let cells = path.cells();
    let on = (i64::from(at.x), i64::from(at.y));
    let i = cells.iter().position(|cell| (cell.x, cell.y) == on)?;
    Some(path.at(path.stopped_in(map, &cells, i)?))
}

/// Whether a tile of another grid is in the way of what comes to `at`.
fn is_shaded(grids: &Grids, at: Position, way: Heading) -> bool {
    let Some(grid) = grids.get(at.grid) else {
        return true;
    };
    let level = grid.transform.level.saturating_add(at.z);
    let others = grids.in_sector(grid.sector).filter(|g| g.id != at.grid);
    others.into_iter().any(|other| {
        let Some(level) = other.level(level.saturating_sub(other.transform.level)) else {
            return false;
        };
        let map = &level.tile_map;
        (1..=FAR).any(|out| {
            let (x, y) = before(at, way, out);
            let (x, y) = grid.transform.to_parent(x, y);
            let (x, y) = other.transform.from_parent(x, y);
            let tile = |v: i64| u16::try_from(v.div_euclid(TILE)).ok();
            let kind = tile(x).zip(tile(y)).and_then(|(x, y)| map.tile(x, y));
            kind.is_some_and(|k| k != TileKind::Space)
        })
    })
}

/// The point `out` tiles before the middle of `at`, for what flies `way`.
fn before(at: Position, way: Heading, out: i64) -> (i64, i64) {
    let on = |v: u16, d: i8| (i64::from(v) - i64::from(d) * out) * TILE + TILE / 2;
    (on(at.x, way.dx()), on(at.y, way.dy()))
}

/// Leave the trace of a stone that hits `at`, for the window to draw.
pub(super) fn streak(world: &mut World, grids: &Grids, at: Position, way: Heading) {
    let Some(grid) = grids.get(at.grid) else {
        return;
    };
    let to_world = |(x, y): (i64, i64)| grid.transform.to_parent(x, y);
    let map = grid.level(at.z).map(|l| &l.tile_map);
    let met = map.and_then(|map| surface(map, at, way));
    let stone = ShotTrace {
        weapon: Weapon::Meteoroid,
        sector: grid.sector,
        level: grid.transform.level.saturating_add(at.z),
        from: to_world(before(at, way, FAR)),
        to: to_world(met.unwrap_or(before(at, way, 0))),
        until: 65536,
        drift: (0, 0),
        fired: None,
        end: Some(ShotEnd::Tile(at)),
    };
    trace::keep(world, stone);
}
