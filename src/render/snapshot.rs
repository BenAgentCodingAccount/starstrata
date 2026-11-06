// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! RenderSnapshot: an engine-agnostic, read-only snapshot of simulation state
//! consumed by renderers.
//!
//! `build_snapshot` builds one from a `GameEngine` without mutating it.
//! Renderers (terminal, graphics) draw from this snapshot; they never touch
//! the engine directly.

use crate::game::world::TileKind;
use crate::game::{GameEngine, Position};

/// RGBA color stub.
pub type Color = (u8, u8, u8, u8);

/// Sprite identifier stub.
pub type SpriteId = u32;

/// A single renderable entity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderEntity {
    pub sprite: SpriteId,
    pub position: (u32, u32),
    pub layer: u8,
    pub tint: Color,
}

/// Read-only snapshot of everything a renderer needs to draw one frame.
///
/// Owns its tile data so renderers can borrow it freely for the duration of
/// a draw call without holding engine borrows across ticks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderSnapshot {
    /// Tile grid, row-major, `width * height` cells.
    pub tiles: Vec<TileKind>,
    /// Grid width in tiles.
    pub width: u32,
    /// Grid height in tiles.
    pub height: u32,
    /// Player position if present, in tile coords.
    pub player_position: Option<(u32, u32)>,
    /// Monotonic tick count from the engine (read-only bookkeeping).
    pub tick_count: u64,
    /// Optional debug text overlay.
    pub debug_text: String,
    /// Entities to render.
    pub entities: Vec<RenderEntity>,
}

impl RenderSnapshot {
    /// Build a [`RenderSnapshot`](RenderSnapshot) read-only from `engine`.
    ///
    /// Reads `engine.tile_map()`, `engine.player_position()`,
    /// `engine.tick_count()`, and `engine.render_entities()` without
    /// mutating the engine.
    pub fn build_snapshot(engine: &GameEngine) -> Self {
        build_snapshot(engine)
    }
}

/// Build a [`RenderSnapshot`] from a `GameEngine` using only engine getters.
///
/// This is the canonical constructor for [`RenderSnapshot`].
pub fn build_snapshot(engine: &GameEngine) -> RenderSnapshot {
    let tile_map = engine.tile_map();
    let width = u32::from(tile_map.width());
    let height = u32::from(tile_map.height());

    let mut tiles = Vec::with_capacity(width as usize * height as usize);
    for y in 0..tile_map.height() {
        for x in 0..tile_map.width() {
            tiles.push(tile_map.tile(x, y).expect("in-bounds tile"));
        }
    }

    let player_position = engine
        .player_position()
        .map(|Position(x, y)| (u32::from(x), u32::from(y)));

    RenderSnapshot {
        tiles,
        width,
        height,
        player_position,
        tick_count: engine.tick_count(),
        debug_text: String::new(),
        entities: engine.render_entities(),
    }
}

/// Convert a [`RenderSnapshot`] into a `Vec<Vec<char>>` grid for terminal
/// rendering.
///
/// - `TileKind::Wall` → `'#'`
/// - `TileKind::Floor` → `'.'`
/// - `'@'` is placed at the player position (clamped into bounds).
/// - Zero width or height returns `vec![]`.
///
/// # Entity-dropping limitation
///
/// `RenderSnapshot::entities` are **not** represented in the grid output.
/// `snapshot_to_grid` only renders tiles and the player marker. Entity
/// sprites are dropped because a `char` grid cannot encode sprite IDs, layers,
/// or tints. This is a known limitation of the terminal path; the graphics
/// path (P0-4) will consume `entities` directly.
pub fn snapshot_to_grid(snapshot: &RenderSnapshot) -> Vec<Vec<char>> {
    if snapshot.width == 0 || snapshot.height == 0 {
        return vec![];
    }

    let width = snapshot.width as usize;
    let height = snapshot.height as usize;

    let mut grid: Vec<Vec<char>> = (0..height).map(|_| vec!['.'; width]).collect();

    // Fill walls
    for (y, row) in grid.iter_mut().enumerate().take(height) {
        for (x, cell) in row.iter_mut().enumerate().take(width) {
            let tile_idx = y * width + x;
            if tile_idx < snapshot.tiles.len() && snapshot.tiles[tile_idx] == TileKind::Wall {
                *cell = '#';
            }
        }
    }

    // Place '@' at player position, clamped into bounds
    if let Some((px, py)) = snapshot.player_position {
        let cx = px.min(width as u32 - 1) as usize;
        let cy = py.min(height as u32 - 1) as usize;
        grid[cy][cx] = '@';
    }

    grid
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::TileKind;
    use crate::game::TileMap;

    fn test_engine() -> GameEngine {
        let mut tile_map = TileMap::filled(
            TileMap::TEST_ROOM_WIDTH,
            TileMap::TEST_ROOM_HEIGHT,
            TileKind::Floor,
        );
        for x in 0..TileMap::TEST_ROOM_WIDTH {
            let _ = tile_map.set_tile(x, 0, TileKind::Wall);
            let _ = tile_map.set_tile(x, TileMap::TEST_ROOM_HEIGHT - 1, TileKind::Wall);
        }
        for y in 0..TileMap::TEST_ROOM_HEIGHT {
            let _ = tile_map.set_tile(0, y, TileKind::Wall);
            let _ = tile_map.set_tile(TileMap::TEST_ROOM_WIDTH - 1, y, TileKind::Wall);
        }
        let mut engine = GameEngine::new(tile_map);
        let player = crate::game::test_room::setup_test_room(&mut engine.ecs);
        engine.set_player(player);
        engine
    }

    #[test]
    fn snapshot_determinism() {
        let a = build_snapshot(&test_engine());
        let b = build_snapshot(&test_engine());
        assert_eq!(a, b);
    }

    #[test]
    fn snapshot_to_grid_places_player_at_position() {
        let engine = test_engine();
        let snapshot = build_snapshot(&engine);
        let grid = snapshot_to_grid(&snapshot);

        let pos = engine.player_position().expect("player position");
        let (px, py) = (u32::from(pos.0), u32::from(pos.1));
        assert_eq!(grid[py as usize][px as usize], '@');
    }

    #[test]
    fn snapshot_to_grid_oob_player_clamped_no_panic() {
        let snapshot = RenderSnapshot {
            tiles: vec![TileKind::Floor; 9],
            width: 3,
            height: 3,
            player_position: Some((100, 100)),
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![],
        };
        let grid = snapshot_to_grid(&snapshot);
        assert_eq!(grid.len(), 3);
        assert_eq!(grid[0].len(), 3);
        // Player clamped to (2, 2)
        assert_eq!(grid[2][2], '@');
    }

    #[test]
    fn snapshot_to_grid_zero_dims_returns_empty() {
        let snapshot = RenderSnapshot {
            tiles: vec![],
            width: 0,
            height: 5,
            player_position: None,
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![],
        };
        assert_eq!(snapshot_to_grid(&snapshot), Vec::<Vec<char>>::new());

        let snapshot = RenderSnapshot {
            tiles: vec![],
            width: 5,
            height: 0,
            player_position: None,
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![],
        };
        assert_eq!(snapshot_to_grid(&snapshot), Vec::<Vec<char>>::new());
    }

    #[test]
    fn build_snapshot_reflects_engine_state() {
        let engine = test_engine();
        let snapshot = build_snapshot(&engine);
        assert_eq!(snapshot.width, u32::from(TileMap::TEST_ROOM_WIDTH));
        assert_eq!(snapshot.height, u32::from(TileMap::TEST_ROOM_HEIGHT));
        assert_eq!(snapshot.tick_count, engine.tick_count());
        assert_eq!(
            snapshot.player_position,
            engine
                .player_position()
                .map(|Position(x, y)| (u32::from(x), u32::from(y)))
        );
        // Border walls present
        assert_eq!(snapshot.tiles[0], TileKind::Wall);
    }
}
