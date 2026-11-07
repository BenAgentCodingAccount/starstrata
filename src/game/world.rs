//! Tile map, grid geometry, and core spatial components.
//!
//! Pure simulation data: no rendering, no external input libraries, no delta
//! time (AGENTS.md Rule #1 and #2). Coordinates are row-major `u16` pairs.

/// Kind of tile occupying a grid cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileKind {
    /// Blocks movement (`is_blocked` returns true).
    Wall,
    /// Walkable.
    Floor,
}

/// Fixed-size, row-major tile grid. Width/height fixed at construction.
pub struct TileMap {
    width: u16,
    height: u16,
    tiles: Vec<TileKind>,
}

impl TileMap {
    /// Fixed dimensions for Phase 1 test rooms: 10x10.
    pub const TEST_ROOM_WIDTH: u16 = 10;
    pub const TEST_ROOM_HEIGHT: u16 = 10;

    /// Build a map of the given size, every cell initialized to `fill`.
    ///
    /// Assumption: `width * height` fits in `usize` (guaranteed for `u16`
    /// dimensions on all supported targets).
    pub fn filled(width: u16, height: u16, fill: TileKind) -> Self {
        Self {
            width,
            height,
            tiles: vec![fill; usize::from(width) * usize::from(height)],
        }
    }

    pub fn width(&self) -> u16 {
        self.width
    }

    pub fn height(&self) -> u16 {
        self.height
    }

    /// True when `(x, y)` lies inside the grid.
    pub fn in_bounds(&self, x: u16, y: u16) -> bool {
        x < self.width && y < self.height
    }

    fn index(&self, x: u16, y: u16) -> usize {
        // Row-major layout: y * width + x.
        usize::from(y) * usize::from(self.width) + usize::from(x)
    }

    pub fn tile(&self, x: u16, y: u16) -> Option<TileKind> {
        if self.in_bounds(x, y) {
            Some(self.tiles[self.index(x, y)])
        } else {
            None
        }
    }

    /// Set the tile at (x, y) to `kind`. Returns `Err` if out of bounds.
    pub fn set_tile(&mut self, x: u16, y: u16, kind: TileKind) -> Result<(), &'static str> {
        if !self.in_bounds(x, y) {
            return Err("set_tile out of bounds");
        }
        let idx = self.index(x, y);
        self.tiles[idx] = kind;
        Ok(())
    }

    /// A tile blocks movement if it is out of bounds or a `Wall`.
    /// Walls are the only blocking `TileKind`.
    pub fn is_blocked(&self, x: u16, y: u16) -> bool {
        !self.in_bounds(x, y) || self.tile(x, y) == Some(TileKind::Wall)
    }
}

/// Entity position on the tile grid, in whole tiles (no sub-tile coords).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, bevy_ecs::component::Component)]
pub struct Position(pub u16, pub u16);

/// Stable entity identifier used by the save/load system to track entities
/// across save/load cycles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, bevy_ecs::component::Component)]
pub struct PersistId(pub u64);

/// Queued request to move an entity by a tile delta, resolved on the next
/// tick. Buffered in `GameEngine`'s input buffer; one intent consumed per tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, bevy_ecs::component::Component)]
pub struct MoveIntent {
    pub dx: i16,
    pub dy: i16,
}

impl MoveIntent {
    pub const fn new(dx: i16, dy: i16) -> Self {
        Self { dx, dy }
    }

    pub const fn up() -> Self {
        Self::new(0, -1)
    }

    pub const fn down() -> Self {
        Self::new(0, 1)
    }

    pub const fn left() -> Self {
        Self::new(-1, 0)
    }

    pub const fn right() -> Self {
        Self::new(1, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_bounds_respects_edges() {
        let map = TileMap::filled(4, 3, TileKind::Floor);
        assert!(map.in_bounds(0, 0));
        assert!(map.in_bounds(3, 2));
        assert!(!map.in_bounds(4, 2));
        assert!(!map.in_bounds(3, 3));
        assert!(!map.in_bounds(0, 5));
    }

    #[test]
    fn out_of_bounds_is_blocked() {
        let map = TileMap::filled(4, 3, TileKind::Floor);
        assert!(map.is_blocked(4, 0));
        assert!(map.is_blocked(0, 3));
        assert!(!map.is_blocked(1, 1));
    }

    #[test]
    fn wall_is_blocked_floor_is_not() {
        let mut map = TileMap::filled(4, 3, TileKind::Floor);
        let _ = map.set_tile(2, 1, TileKind::Wall);
        assert!(map.is_blocked(2, 1));
        assert!(!map.is_blocked(1, 1));
    }

    #[test]
    fn row_major_layout() {
        let mut map = TileMap::filled(3, 2, TileKind::Floor);
        let _ = map.set_tile(2, 1, TileKind::Wall);
        assert_eq!(map.tile(2, 1), Some(TileKind::Wall));
        assert_eq!(map.tile(1, 0), Some(TileKind::Floor));
    }
}
