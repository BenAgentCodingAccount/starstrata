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
use crate::render::ui::UiElement;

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
    /// Optional debug text overlay (used by terminal renderer).
    pub debug_text: String,
    /// Entities to render.
    pub entities: Vec<RenderEntity>,
    /// Immediate-mode UI elements to draw (graphics renderer).
    pub ui: Vec<UiElement>,
}

/// Build a [`RenderSnapshot`] from a `GameEngine` using only engine getters.
///
/// This is the canonical constructor for [`RenderSnapshot`].
pub fn build_snapshot(engine: &mut GameEngine) -> RenderSnapshot {
    let tile_map = engine.tile_map();
    let width = tile_map.width_u32();
    let height = tile_map.height_u32();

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
        ui: Vec::new(),
    }
}

/// Convert a [`RenderSnapshot`] into a `Vec<Vec<char>>` grid for terminal
/// rendering.
///
/// Tile glyphs:
/// - `TileKind::Wall` → `'#'`
/// - `TileKind::Floor` → `'.'`
/// - `TileKind::Door` → `'+'`
/// - `TileKind::Airlock` → `'A'`
/// - `TileKind::Machine` → `'M'`
/// - `TileKind::Storage` → `'S'`
/// - `TileKind::Cable` → `'='`
///
/// - `'@'` is placed at the player position (clamped into bounds).
/// - Entities are drawn as characters based on sprite ID:
///   - Sprite 0 → `'#'` (Wall)
///   - Sprite 1 → `'.'` (Floor)
///   - Sprite 2 → `'@'` (Player)
///   - Sprite 3 → `'c'` (Crew)
///   - Sprite 4 → `'!'` (Item)
///   - Other → `'?'` (Unknown)
/// - Zero width or height returns `vec![]`.
pub fn snapshot_to_grid(snapshot: &RenderSnapshot) -> Vec<Vec<char>> {
    if snapshot.width == 0 || snapshot.height == 0 {
        return vec![];
    }

    let width = snapshot.width as usize;
    let height = snapshot.height as usize;

    let mut grid: Vec<Vec<char>> = (0..height).map(|_| vec!['.'; width]).collect();

    // Fill all tile kinds with their glyphs
    for (y, row) in grid.iter_mut().enumerate().take(height) {
        for (x, cell) in row.iter_mut().enumerate().take(width) {
            let tile_idx = y * width + x;
            if tile_idx < snapshot.tiles.len() {
                *cell = match snapshot.tiles[tile_idx] {
                    TileKind::Wall => '#',
                    TileKind::Floor => '.',
                    TileKind::Door => '+',
                    TileKind::Airlock => 'A',
                    TileKind::Machine => 'M',
                    TileKind::Storage => 'S',
                    TileKind::Cable => '=',
                };
            }
        }
    }

    // Place '@' at player position, clamped into bounds
    if let Some((px, py)) = snapshot.player_position {
        let cx = px.min(width as u32 - 1) as usize;
        let cy = py.min(height as u32 - 1) as usize;
        grid[cy][cx] = '@';
    }

    // Draw entities as characters based on sprite ID
    for entity in &snapshot.entities {
        let cx = entity.position.0.min(width as u32 - 1) as usize;
        let cy = entity.position.1.min(height as u32 - 1) as usize;
        let ch = match entity.sprite {
            0 => '#', // Wall
            1 => '.', // Floor
            2 => '@', // Player
            3 => 'c', // Crew
            4 => '!', // Item
            _ => '?', // Unknown
        };
        grid[cy][cx] = ch;
    }

    grid
}
