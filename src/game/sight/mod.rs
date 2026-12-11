//! Seeing down through floors, and telling rooms from the outside
//! (`docs/design/z-levels.md`, *Drawing*). Pure simulation: the snapshot
//! and the look window both read it, so they never disagree.
//!
//! - A tile whose floor lets sight through (Open, a ladder, Space) shows
//!   the level below, down to [`SEE_BELOW_LEVELS`] levels.
//! - Seen through Space, a tile inside a room ([`inside_rooms`]) shows its
//!   roof, which hides what is on it and stops the view there. Through a
//!   hole (Open, a ladder) there is no ceiling, so the tile itself shows.
//! - Space seen through Space is just space: the view stops at the top of
//!   a column of Space, so open space is not drawn darker than it is.

use std::collections::BTreeMap;

use crate::game::defs::{Defs, RoomPart};
use crate::game::grid::Grid;
use crate::game::vertical::SEE_BELOW_LEVELS;
use crate::game::world::{TileKind, TileMap};

/// Which tiles of `map` are inside a room, row-major: the tiles the
/// outside cannot reach without crossing a [`RoomPart::Bound`]. The
/// outside is every [`RoomPart::Outside`] tile and every tile on the map's
/// edge that is not a bound (the map ends there, open to beyond). Bounds
/// themselves are never inside. `part` is each kind's part, by
/// `kind as usize`.
pub fn inside_rooms(map: &TileMap, part: &[RoomPart]) -> Vec<bool> {
    const OPEN: u8 = 0; // Not yet reached, not a bound.
    const BOUND: u8 = 1;
    const OUT: u8 = 2; // Reached from the outside.
    let (w, h) = (usize::from(map.width()), usize::from(map.height()));
    let (tiles, _) = map.cells();
    if w == 0 || h == 0 {
        return Vec::new();
    }
    let mut state: Vec<u8> = tiles
        .iter()
        .map(|k| match part[*k as usize] {
            RoomPart::Inside => OPEN,
            RoomPart::Bound => BOUND,
            RoomPart::Outside => OUT,
        })
        .collect();
    let mut queue: Vec<usize> = Vec::with_capacity(tiles.len());
    queue.extend((0..tiles.len()).filter(|&i| state[i] == OUT));
    let reach = |i: usize, state: &mut Vec<u8>, queue: &mut Vec<usize>| {
        if state[i] == OPEN {
            state[i] = OUT;
            queue.push(i);
        }
    };
    // The map's edge is open to beyond.
    for x in 0..w {
        reach(x, &mut state, &mut queue);
        reach((h - 1) * w + x, &mut state, &mut queue);
    }
    for y in 0..h {
        reach(y * w, &mut state, &mut queue);
        reach(y * w + w - 1, &mut state, &mut queue);
    }
    while let Some(i) = queue.pop() {
        let x = i % w;
        if x > 0 {
            reach(i - 1, &mut state, &mut queue);
        }
        if x + 1 < w {
            reach(i + 1, &mut state, &mut queue);
        }
        if i >= w {
            reach(i - w, &mut state, &mut queue);
        }
        if i + w < tiles.len() {
            reach(i + w, &mut state, &mut queue);
        }
    }
    state.into_iter().map(|s| s == OPEN).collect()
}

/// Where looking down from a tile stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SightEnd {
    /// How many levels down the view reaches: 0 sees the tile itself.
    pub depth: u8,
    /// The tile at `depth` is a room seen through Space: its roof shows,
    /// not what is on it.
    pub roof: bool,
}

/// Looking down through one grid's levels. Built once for a frame or a
/// look; it works out each level's rooms only when a view first needs
/// them.
pub struct SightDown<'a> {
    grid: &'a Grid,
    /// Tiles per row, shared by every level of the grid.
    width: usize,
    /// Whether each tile kind's floor lets sight through, by `kind as usize`.
    sight: [bool; TileKind::ALL.len()],
    /// Each tile kind's part in a room, by `kind as usize`.
    part: [RoomPart; TileKind::ALL.len()],
    /// The rooms of each level a view has reached ([`inside_rooms`]).
    rooms: BTreeMap<i16, Vec<bool>>,
}

/// The tiles of the levels a view passes, row-major: entry `d` is level
/// `z - d`, down to the grid's lowest level.
type Column<'a> = Vec<&'a [TileKind]>;

impl<'a> SightDown<'a> {
    /// A view down through `grid`, with each kind's rules from `defs`.
    pub fn new(grid: &'a Grid, defs: &Defs) -> Self {
        let mut sight = [false; TileKind::ALL.len()];
        let mut part = [RoomPart::Inside; TileKind::ALL.len()];
        for kind in TileKind::ALL {
            let def = defs.tile(kind);
            sight[kind as usize] = def.vertical.sight;
            part[kind as usize] = def.room;
        }
        Self {
            grid,
            width: usize::from(grid.levels.size().0),
            sight,
            part,
            rooms: BTreeMap::new(),
        }
    }

    /// The tiles of level `z` and the `limit` levels below it.
    fn column(&self, z: i16, limit: u8) -> Column<'a> {
        let grid = self.grid;
        (0..=i16::from(limit))
            .map_while(|d| grid.level(z - d).map(|l| l.tile_map.cells().0))
            .collect()
    }

    /// Whether tile `idx` of level `z` is inside a room.
    fn inside(&mut self, idx: usize, z: i16) -> bool {
        let Some(level) = self.grid.level(z) else {
            return false;
        };
        let part = &self.part;
        let rooms = self
            .rooms
            .entry(z)
            .or_insert_with(|| inside_rooms(&level.tile_map, part));
        rooms.get(idx).copied().unwrap_or(false)
    }

    /// Where the view down from `(x, y)` on level `z` stops, at most
    /// `limit` levels down (and never past [`SEE_BELOW_LEVELS`] or the
    /// grid's lowest level). See the module docs for the rules.
    pub fn from(&mut self, x: u16, y: u16, z: i16, limit: u8) -> SightEnd {
        let limit = limit.min(SEE_BELOW_LEVELS);
        let (w, h) = self.grid.levels.size();
        if x >= w || y >= h {
            return SightEnd::default();
        }
        let column = self.column(z, limit);
        let idx = usize::from(y) * self.width + usize::from(x);
        self.end(&column, idx, z, limit)
    }

    /// [`Self::from`] for every tile of level `z`, row-major:
    /// `(depths, roofs)`.
    pub fn all(&mut self, z: i16, limit: u8) -> (Vec<u8>, Vec<bool>) {
        let limit = limit.min(SEE_BELOW_LEVELS);
        let column = self.column(z, limit);
        let cells = column.first().map_or(0, |tiles| tiles.len());
        let mut depths = vec![0u8; cells];
        let mut roofs = vec![false; cells];
        for idx in 0..cells {
            let end = self.end(&column, idx, z, limit);
            depths[idx] = end.depth;
            roofs[idx] = end.roof;
        }
        (depths, roofs)
    }

    /// Where the view down from tile `idx` of level `z` (`column[0]`)
    /// stops, at most `limit` levels down.
    fn end(&mut self, column: &Column<'a>, idx: usize, z: i16, limit: u8) -> SightEnd {
        let levels = column.len().min(usize::from(limit) + 1);
        let mut kinds = [TileKind::Space; SEE_BELOW_LEVELS as usize + 1];
        for (d, tiles) in column.iter().take(levels).enumerate() {
            kinds[d] = tiles[idx];
        }
        let mut depth = 0usize;
        while depth + 1 < levels && self.sight[kinds[depth] as usize] {
            depth += 1;
            if kinds[depth - 1] == TileKind::Space
                && self.part[kinds[depth] as usize] == RoomPart::Inside
                && self.inside(idx, z - depth as i16)
            {
                return SightEnd {
                    depth: depth as u8,
                    roof: true,
                };
            }
        }
        // Space seen through Space is just space: stop at the top of it.
        while depth > 0 && kinds[depth] == TileKind::Space && kinds[depth - 1] == TileKind::Space {
            depth -= 1;
        }
        SightEnd {
            depth: depth as u8,
            roof: false,
        }
    }
}

#[cfg(test)]
mod tests;
