// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! RenderSnapshot: an engine-agnostic, read-only snapshot of simulation state
//! consumed by renderers.
//!
//! `build_snapshot` builds one from a `GameEngine` without mutating it.
//! Renderers (terminal, graphics) draw from this snapshot; they never touch
//! the engine directly.

use std::collections::HashSet;

use crate::game::power::NetworkPower;
use crate::game::world::{TileKind, TileState};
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
    /// True when the entity's facing direction is left (dx < 0).
    /// Entities without a Facing component get false.
    pub flip_x: bool,
}

/// An inventory row for display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryRow {
    /// Slot number (0-based).
    pub slot: u8,
    /// Item name (e.g., "Ration").
    pub name: String,
    /// Item count.
    pub count: u16,
}

/// A single item stack on the ground, for the pick-up list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroundItemRow {
    /// The item entity's `PersistId`.
    pub id: u64,
    /// Item name (e.g., "Ration").
    pub name: String,
    /// Stack count on the tile.
    pub count: u16,
    /// How many of these fit in the inventory (`min(count, space_for)`).
    pub fits: u16,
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
    /// Tile states (doors/airlocks) row-major, same layout as `tiles`.
    /// `None` for tiles without state (floor, wall, etc.).
    pub tile_states: Vec<Option<TileState>>,
    /// Player inventory rows for display (only occupied slots).
    pub inventory: Vec<InventoryRow>,
    /// Item stacks on the player's tile, sorted by ascending id.
    pub ground_items: Vec<GroundItemRow>,
    /// Crew debug info for the F3 overlay and F4 path view.
    pub crew: Vec<CrewDebug>,
    /// Power readout: which machines are unpowered and the per-network
    /// supply/demand, copied from `PowerStatus` in the same order.
    pub power: PowerView,
}

/// Power readout for a renderer.
///
/// `unpowered_machines` lists every `Machine` tile on the map that is not
/// powered (off, unconnected or shed). Entries are `(x, y)` tile coords,
/// sorted by `(x, y)`, matching `PowerStatus::powered`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PowerView {
    /// Every `Machine` tile on the map that is not powered (off, unconnected
    /// or shed), sorted by `(x, y)`.
    pub unpowered_machines: Vec<(u16, u16)>,
    /// Per-network power, copied from `PowerStatus::networks` in the same
    /// order.
    pub networks: Vec<NetworkPower>,
}

/// Debug info for a crew member, shown in the F3 overlay and F4 path view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrewDebug {
    /// Crew entity's PersistId.
    pub id: u64,
    /// Crew role name.
    pub role: &'static str,
    /// Current phase: "home" or "work".
    pub phase: &'static str,
    /// Crew position in tile coordinates.
    pub position: (u32, u32),
    /// Remaining path steps (empty when idle).
    pub path: Vec<(u32, u32)>,
}

/// Build a [`RenderSnapshot`] from a `GameEngine` using only engine getters.
///
/// This is the canonical constructor for [`RenderSnapshot`].
pub fn build_snapshot(engine: &mut GameEngine) -> RenderSnapshot {
    let tile_map = engine.tile_map();
    let width = tile_map.width_u32();
    let height = tile_map.height_u32();

    let mut tiles = Vec::with_capacity(width as usize * height as usize);
    let mut tile_states = Vec::with_capacity(width as usize * height as usize);
    for y in 0..tile_map.height() {
        for x in 0..tile_map.width() {
            tiles.push(tile_map.tile(x, y).expect("in-bounds tile"));
            tile_states.push(tile_map.state(x, y));
        }
    }

    let player_position = engine
        .player_position()
        .map(|Position(x, y)| (u32::from(x), u32::from(y)));

    // Build inventory rows for the player
    let inventory = if let Some(player) = engine.player() {
        if let Some(container) = engine.ecs.get::<crate::game::world::ItemContainer>(player) {
            container
                .inventory
                .slots
                .iter()
                .enumerate()
                .filter_map(|(slot, item_opt)| {
                    item_opt.map(|item| {
                        let name = crate::game::items::item_kind(item.item_type_id)
                            .map(|k| k.name)
                            .unwrap_or("Unknown")
                            .to_string();
                        InventoryRow {
                            slot: slot as u8,
                            name,
                            count: item.stack_count,
                        }
                    })
                })
                .collect()
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };

    RenderSnapshot {
        tiles,
        width,
        height,
        player_position,
        tick_count: engine.tick_count(),
        debug_text: String::new(),
        entities: engine.render_entities(),
        ui: Vec::new(),
        tile_states,
        inventory,
        ground_items: engine.ground_items(),
        crew: engine.crew_debug(),
        power: power_view(engine),
    }
}

/// Build the [`PowerView`] for a snapshot from the engine's current
/// `PowerStatus`.
fn power_view(engine: &GameEngine) -> PowerView {
    let power_status = engine.power_status();
    let powered: HashSet<(u16, u16)> = power_status.powered.iter().copied().collect();

    let tile_map = engine.tile_map();
    let mut unpowered_machines = Vec::new();
    for y in 0..tile_map.height() {
        for x in 0..tile_map.width() {
            if tile_map.tile(x, y) == Some(TileKind::Machine) && !powered.contains(&(x, y)) {
                unpowered_machines.push((x, y));
            }
        }
    }
    unpowered_machines.sort();

    PowerView {
        unpowered_machines,
        networks: power_status.networks.clone(),
    }
}

/// Convert a [`RenderSnapshot`] into a `Vec<Vec<char>>` grid for terminal
/// rendering.
///
/// Tile glyphs:
/// - `TileKind::Wall` → `'#'`
/// - `TileKind::Floor` → `'.'`
/// - `TileKind::Door` → `'+'` (closed) or `'/'` (open)
/// - `TileKind::Airlock` → `'A'` (sealed) or `'a'` (unsealed)
/// - `TileKind::Machine` → `'M'` when powered, `'m'` when unpowered
///   (see [`PowerView::unpowered_machines`])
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

    // Set of unpowered machine (x, y) coords, built once per grid.
    let unpowered_machines: HashSet<(u16, u16)> =
        snapshot.power.unpowered_machines.iter().copied().collect();

    // Fill all tile kinds with their glyphs
    for (y, row) in grid.iter_mut().enumerate().take(height) {
        for (x, cell) in row.iter_mut().enumerate().take(width) {
            let tile_idx = y * width + x;
            if tile_idx < snapshot.tiles.len() {
                let state = snapshot.tile_states.get(tile_idx).and_then(|s| *s);
                *cell = match snapshot.tiles[tile_idx] {
                    TileKind::Wall => '#',
                    TileKind::Ground => ',',
                    TileKind::Space => ' ',
                    TileKind::Subfloor => ':',
                    TileKind::Floor => '.',
                    TileKind::Door => match state {
                        Some(TileState::Door { open: true }) => '/',
                        _ => '+', // closed or no state
                    },
                    TileKind::Airlock => match state {
                        Some(TileState::Airlock { sealed: false }) => 'a',
                        _ => 'A', // sealed or no state
                    },
                    TileKind::Machine => {
                        if unpowered_machines.contains(&(x as u16, y as u16)) {
                            'm'
                        } else {
                            'M'
                        }
                    }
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
            0 => '#',             // Wall
            1 => '.',             // Floor
            2 => '@',             // Player
            3 | 9 | 10 => 'c',    // Crew (generic, engineer, quartermaster)
            4 | 6 | 7 | 8 => '!', // Item (generic, wrench, ration, battery)
            5 => 'R',             // Reactor
            _ => '?',             // Unknown
        };
        grid[cy][cx] = ch;
    }

    grid
}

/// Format inventory rows into terminal lines.
///
/// Returns a vector of strings: first "Inventory:", then one line per
/// occupied slot as `  [1] Ration x5` (slot is 1-based), or just
/// `  (empty)` if inventory is empty.
pub fn inventory_lines(snapshot: &RenderSnapshot) -> Vec<String> {
    let mut lines = vec!["Inventory:".to_string()];

    if snapshot.inventory.is_empty() {
        lines.push("  (empty)".to_string());
    } else {
        for row in &snapshot.inventory {
            lines.push(format!("  [{}] {} x{}", row.slot + 1, row.name, row.count));
        }
    }

    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inventory_lines_empty() {
        let snapshot = RenderSnapshot {
            tiles: vec![],
            width: 10,
            height: 10,
            player_position: None,
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![],
            ui: vec![],
            tile_states: vec![],
            inventory: vec![],
            ground_items: vec![],
            crew: vec![],
            power: PowerView::default(),
        };
        let lines = inventory_lines(&snapshot);
        assert_eq!(lines, vec!["Inventory:", "  (empty)"]);
    }

    #[test]
    fn inventory_lines_with_items() {
        let snapshot = RenderSnapshot {
            tiles: vec![],
            width: 10,
            height: 10,
            player_position: None,
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![],
            ui: vec![],
            tile_states: vec![],
            inventory: vec![
                InventoryRow {
                    slot: 0,
                    name: "Ration".to_string(),
                    count: 5,
                },
                InventoryRow {
                    slot: 2,
                    name: "Wrench".to_string(),
                    count: 1,
                },
            ],
            ground_items: vec![],
            crew: vec![],
            power: PowerView::default(),
        };
        let lines = inventory_lines(&snapshot);
        assert_eq!(
            lines,
            vec!["Inventory:", "  [1] Ration x5", "  [3] Wrench x1",]
        );
    }

    #[test]
    fn snapshot_grid_renders_ground_space_subfloor_glyphs() {
        let snapshot = RenderSnapshot {
            tiles: vec![TileKind::Ground, TileKind::Space, TileKind::Subfloor],
            width: 3,
            height: 1,
            player_position: None,
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![],
            ui: vec![],
            tile_states: vec![None, None, None],
            inventory: vec![],
            ground_items: vec![],
            crew: vec![],
            power: PowerView::default(),
        };
        let grid = snapshot_to_grid(&snapshot);
        assert_eq!(grid, vec![vec![',', ' ', ':']]);
    }
}
