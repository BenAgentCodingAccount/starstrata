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

use crate::game::atmosphere::holds_air;
use crate::game::construction::{site_options, top_to_structure, SiteAction};
use crate::game::power::NetworkPower;
use crate::game::world::{Facing, PlayerCommand, TileKind, TileMap, TileState};
use crate::game::{Defs, GameEngine, Grid, GridId, GridTransform, PlayerAction, PlayerActionKind};
use crate::render::atmos_colors::AtmosOverlayMode;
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

/// The player's timed action for display: a label such as "Building Wall",
/// its progress out of `total` ticks, and its whole percentage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerActionView {
    /// What the player is doing, e.g. "Building Wall" or "Deconstructing
    /// Floor".
    pub label: String,
    /// Ticks of work done.
    pub progress: u16,
    /// Ticks of work the action needs.
    pub total: u16,
    /// Progress as a whole percentage, `0..=100`.
    pub percent: u16,
    /// True for a deconstruct (the bar is orange instead of green).
    pub deconstruct: bool,
}

impl PlayerActionView {
    /// The display view of a simulation [`PlayerAction`].
    pub fn from_action(action: &PlayerAction, defs: &Defs) -> Self {
        let (label, deconstruct) = match action.kind {
            PlayerActionKind::Build(structure) => (
                format!("Building {}", defs.structure_name(structure)),
                false,
            ),
            PlayerActionKind::Deconstruct(kind) => {
                (format!("Deconstructing {}", defs.tile_name(kind)), true)
            }
        };
        Self {
            label,
            progress: action.progress,
            total: action.total,
            percent: action.percent(),
            deconstruct,
        }
    }
}

/// A construction site for display: its tile, label, progress, and whether it
/// is a deconstruct site.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiteView {
    /// Tile X coordinate.
    pub x: u16,
    /// Tile Y coordinate.
    pub y: u16,
    /// The build's name (e.g. "Wall") or "Deconstruct".
    pub label: String,
    /// Progress ticks toward the 20-tick completion threshold.
    pub progress: u16,
    /// True when the site is a deconstruct site.
    pub deconstruct: bool,
}

/// A row of the build menu for the tile the player faces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiteMenuRow {
    /// Row label, e.g. "Wall" or "Cancel Wall".
    pub label: String,
    /// Display cost, e.g. "2 Steel Sheet + 1 Machine Parts" (empty for a
    /// cancel row).
    pub cost: String,
    /// Whether the player can afford the cost.
    pub affordable: bool,
    /// The `PlayerCommand` to enqueue when the row is confirmed.
    pub command: PlayerCommand,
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
    /// Player facing direction, if present, in tile coords (dx, dy).
    pub player_facing: Option<(i8, i8)>,
    /// Monotonic tick count from the engine (read-only bookkeeping).
    pub tick_count: u64,
    /// Optional debug text overlay (used by terminal renderer).
    pub debug_text: String,
    /// Entities to render.
    pub entities: Vec<RenderEntity>,
    /// Immediate-mode UI elements to draw (graphics renderer).
    pub ui: Vec<UiElement>,
    /// Construction sites on the map, for the site overlay and progress bars.
    pub sites: Vec<SiteView>,
    /// Build menu rows for the tile the player faces.
    pub site_menu: Vec<SiteMenuRow>,
    /// The label and progress of a site on the faced tile, for the F3 line.
    pub faced_site: Option<(String, u16)>,
    /// The player's timed action in progress, for the HUD progress bar.
    pub player_action: Option<PlayerActionView>,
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
    /// Atmosphere readout: pressure and temperature per tile, row-major,
    /// same layout as `tiles`. Uses 0 for tiles that hold no air.
    pub atmos: AtmosView,
    /// F5 atmosphere overlay mode (Off / Pressure / Temperature). Presentation
    /// state only, set by the graphics loop each frame.
    pub atmos_overlay: AtmosOverlayMode,
    /// Per-tile light level, row-major, `width * height` cells, levels 0-15,
    /// copied from the simulation `LightMap`.
    pub light: Vec<u8>,
    /// Lighting master toggle (F6). When `false`, every tile is drawn at
    /// level 15 (full brightness). Presentation state only, set by the
    /// graphics loop each frame.
    pub lighting_enabled: bool,
    /// Every other grid and the world, posed in this grid's frame.
    pub grids: GridLayers,
}

/// The grids other than the one a snapshot describes, and where the world
/// sits, all in the tile coordinates of the snapshot's own grid (the grid
/// the player is on).
///
/// Drawing everything in that frame is what makes the camera turn with the
/// player's grid: it never needs a transform, and everything else does.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GridLayers {
    /// The world (the space background) as seen from this grid.
    pub world_pose: GridTransform,
    /// Every other grid, in id order.
    pub others: Vec<GridLayer>,
}

/// One other grid: its own drawing data and where it sits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridLayer {
    /// Maps the layer's tile coordinates into the snapshot grid's
    /// coordinates.
    pub pose: GridTransform,
    /// The layer's tiles, light, air, entities and sites, in its own tile
    /// coordinates. Player, menu and UI fields are empty.
    pub snapshot: RenderSnapshot,
}

/// Atmosphere readout for a renderer, row-major, same layout as `tiles`.
///
/// `pressure_pa` is pressure in pascals (0 for tiles holding no air).
/// `temperature_ck` is temperature in hundredths of a kelvin (0 for tiles
/// holding no air).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AtmosView {
    /// Pressure in pascals per tile, row-major, `width * height` cells.
    pub pressure_pa: Vec<u32>,
    /// Temperature in hundredths of a kelvin per tile, row-major,
    /// `width * height` cells.
    pub temperature_ck: Vec<u32>,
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
/// This is the canonical constructor for [`RenderSnapshot`]. The snapshot
/// describes the grid the player is on ([`GameEngine::view_grid`]) in that
/// grid's own tile coordinates; every other grid comes in
/// [`RenderSnapshot::grids`] with its pose in those coordinates.
pub fn build_snapshot(engine: &mut GameEngine) -> RenderSnapshot {
    build_snapshot_blended(engine, 65536)
}

/// How far through a tick a frame is drawn, `elapsed` of `tick` nanoseconds
/// in, as a blend fraction for [`build_snapshot_blended`]: 0 at the start,
/// 65536 at or past the end. Integer maths only.
pub fn tick_blend(elapsed: u128, tick: u128) -> u32 {
    (elapsed.saturating_mul(65536) / tick.max(1)).min(65536) as u32
}

/// [`build_snapshot`] a fraction `t` of the way through the current tick
/// (0 to 65536): every grid is posed where it is drawn between its place
/// before the last tick and its place now ([`Grid::drawn_transform`]), so
/// moving grids glide between ticks. Only poses are blended; tiles and
/// entities are as of the last tick.
///
/// [`Grid::drawn_transform`]: crate::game::Grid::drawn_transform
pub fn build_snapshot_blended(engine: &mut GameEngine, t: u32) -> RenderSnapshot {
    let view = engine.view_grid().id;
    let view_transform = engine.view_grid().drawn_transform(t);
    let player_action = engine
        .player_action()
        .map(|action| PlayerActionView::from_action(&action, engine.defs()));

    let mut snapshot = grid_layer_snapshot(engine, view);
    let others: Vec<GridId> = engine
        .grids
        .iter()
        .map(|g| g.id)
        .filter(|id| *id != view)
        .collect();
    let mut layers = Vec::with_capacity(others.len());
    for id in others {
        let pose = engine
            .grids
            .get(id)
            .expect("listed grid exists")
            .drawn_transform(t)
            .relative_to(&view_transform);
        layers.push(GridLayer {
            pose,
            snapshot: grid_layer_snapshot(engine, id),
        });
    }
    snapshot.grids = GridLayers {
        world_pose: GridTransform::IDENTITY.relative_to(&view_transform),
        others: layers,
    };

    let (map_w, map_h) = {
        let tile_map = &engine.view_grid().tile_map;
        (tile_map.width(), tile_map.height())
    };

    let player_position = engine
        .player_position()
        .map(|p| (u32::from(p.x), u32::from(p.y)));
    let player_facing = engine.player_facing().map(|Facing(dx, dy)| (dx, dy));

    // The tile the player faces: player position + facing, clamped to the map.
    let faced_tile = player_position
        .and_then(|(px, py)| {
            engine
                .player_facing()
                .map(|Facing(dx, dy)| (px as i32 + dx as i32, py as i32 + dy as i32))
        })
        .and_then(|(tx, ty)| {
            if tx >= 0 && ty >= 0 && (tx as u16) < map_w && (ty as u16) < map_h {
                Some((tx as u16, ty as u16))
            } else {
                None
            }
        });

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
                        let name = engine.defs().item_name(item.item_type_id).to_string();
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

    // Build menu for the faced tile.
    let site_menu = match faced_tile {
        Some((fx, fy)) => site_menu_at(engine, fx, fy),
        None => Vec::new(),
    };
    let sites = &snapshot.sites;

    let faced_site = sites
        .iter()
        .find(|s| {
            faced_tile
                .map(|(fx, fy)| s.x == fx && s.y == fy)
                .unwrap_or(false)
        })
        .map(|site| (site.label.clone(), site.progress));

    snapshot.player_position = player_position;
    snapshot.player_facing = player_facing;
    snapshot.tick_count = engine.tick_count();
    snapshot.site_menu = site_menu;
    snapshot.faced_site = faced_site;
    snapshot.player_action = player_action;
    snapshot.inventory = inventory;
    snapshot.ground_items = engine.ground_items();
    snapshot.crew = engine.crew_debug();
    snapshot
}

/// The build menu rows for tile `(x, y)` of the view grid: "Cancel ..." for
/// a site there, otherwise what can be built there and "Deconstruct". The
/// rows' commands act on the faced tile, so the player must face `(x, y)`
/// before one is enqueued.
pub fn site_menu_at(engine: &mut GameEngine, x: u16, y: u16) -> Vec<SiteMenuRow> {
    let view = engine.view_grid().id;
    let site_here = engine
        .construction_sites_on(view)
        .into_iter()
        .find(|(sx, sy, _, _)| (*sx, *sy) == (x, y));
    if let Some((_, _, action, _)) = site_here {
        return vec![SiteMenuRow {
            label: format!("Cancel {}", site_label(engine.defs(), &action)),
            cost: String::new(),
            affordable: true,
            command: PlayerCommand::CancelSite,
        }];
    }
    let player_container = engine
        .player()
        .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p));
    let tile_map = &engine.view_grid().tile_map;
    let defs = engine.defs();
    site_options(tile_map, x, y)
        .into_iter()
        .map(|action| match action {
            SiteAction::Build(structure) => {
                let cost = defs.structure_cost(structure);
                SiteMenuRow {
                    label: defs.structure_name(structure).to_string(),
                    cost: defs.cost_string(cost),
                    affordable: inventory_affords(player_container, cost),
                    command: PlayerCommand::PlaceSite {
                        action: SiteAction::Build(structure),
                    },
                }
            }
            SiteAction::Deconstruct => {
                let cost = deconstruct_refund(defs, tile_map, x, y);
                SiteMenuRow {
                    label: "Deconstruct".to_string(),
                    cost: defs.cost_string(cost),
                    affordable: true,
                    command: PlayerCommand::PlaceSite {
                        action: SiteAction::Deconstruct,
                    },
                }
            }
        })
        .collect()
}

/// A snapshot of one grid's own drawing data, in its tile coordinates:
/// tiles, tile states, air, light, power, entities and construction sites.
/// Player, menu and UI fields are left empty.
fn grid_layer_snapshot(engine: &mut GameEngine, grid: GridId) -> RenderSnapshot {
    let sites: Vec<SiteView> = engine
        .construction_sites_on(grid)
        .into_iter()
        .map(|(x, y, action, progress)| SiteView {
            x,
            y,
            label: site_label(engine.defs(), &action),
            progress,
            deconstruct: matches!(action, SiteAction::Deconstruct),
        })
        .collect();
    let entities = engine.render_entities_on(grid);

    let g = engine.grids.get(grid).expect("grid exists");
    let tile_map = &g.tile_map;
    let width = tile_map.width_u32();
    let height = tile_map.height_u32();
    let cells = width as usize * height as usize;

    let mut tiles = Vec::with_capacity(cells);
    let mut tile_states = Vec::with_capacity(cells);
    let mut pressure_pa = Vec::with_capacity(cells);
    let mut temperature_ck = Vec::with_capacity(cells);
    let mut light = Vec::with_capacity(cells);
    for y in 0..tile_map.height() {
        for x in 0..tile_map.width() {
            tiles.push(tile_map.tile(x, y).expect("in-bounds tile"));
            tile_states.push(tile_map.state(x, y));
            // Atmosphere readout: 0 for tiles that hold no air.
            if holds_air(tile_map, x, y) {
                let mix = g.atmos.mix(x, y);
                pressure_pa.push(mix.pressure_pa() as u32);
                temperature_ck.push(mix.temperature);
            } else {
                pressure_pa.push(0);
                temperature_ck.push(0);
            }
            light.push(g.light.light(x, y).level);
        }
    }

    RenderSnapshot {
        tiles,
        width,
        height,
        player_position: None,
        player_facing: None,
        tick_count: 0,
        debug_text: String::new(),
        entities,
        ui: Vec::new(),
        sites,
        site_menu: Vec::new(),
        faced_site: None,
        player_action: None,
        tile_states,
        inventory: Vec::new(),
        ground_items: Vec::new(),
        crew: Vec::new(),
        power: power_view(g),
        atmos: AtmosView {
            pressure_pa,
            temperature_ck,
        },
        atmos_overlay: AtmosOverlayMode::default(),
        light,
        lighting_enabled: true,
        grids: GridLayers::default(),
    }
}

/// Whether the player's inventory can afford a build cost.
fn inventory_affords(
    container: Option<&crate::game::world::ItemContainer>,
    cost: &[(u16, u16)],
) -> bool {
    let Some(container) = container else {
        return false;
    };
    cost.iter().all(|&(item_type_id, count)| {
        let owned: u16 = container
            .inventory
            .slots
            .iter()
            .filter_map(|s| s.as_ref())
            .filter(|i| i.item_type_id == item_type_id)
            .map(|i| i.stack_count)
            .sum();
        owned >= count
    })
}

/// The refund for deconstructing the tile at `(x, y)`, without mutating the
/// map.
fn deconstruct_refund<'d>(defs: &'d Defs, tile_map: &TileMap, x: u16, y: u16) -> &'d [(u16, u16)] {
    let Some(top) = tile_map.tile(x, y) else {
        return &[];
    };
    match top {
        TileKind::Wall
        | TileKind::Door
        | TileKind::Airlock
        | TileKind::Machine
        | TileKind::Storage
        | TileKind::Cable
        | TileKind::Lamp
        | TileKind::Helm => defs.structure_cost(
            top_to_structure(top).expect("a deconstructable kind maps to a structure"),
        ),
        TileKind::Floor => defs.structure_cost(crate::game::construction::Structure::Floor),
        TileKind::Subfloor => defs.structure_cost(crate::game::construction::Structure::Subfloor),
        TileKind::Ground | TileKind::Space => &[],
    }
}

/// The display label for a site action: the structure's name, or "Deconstruct".
fn site_label(defs: &Defs, action: &SiteAction) -> String {
    match action {
        SiteAction::Build(structure) => defs.structure_name(*structure).to_string(),
        SiteAction::Deconstruct => "Deconstruct".to_string(),
    }
}

/// Build the [`PowerView`] for a snapshot from a grid's current
/// `PowerStatus`.
fn power_view(grid: &Grid) -> PowerView {
    let power_status = &grid.power;
    let powered: HashSet<(u16, u16)> = power_status.powered.iter().copied().collect();

    let tile_map = &grid.tile_map;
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

    // Site tiles render as `%` in the terminal, under entities which draw on
    // top (players, crew, items).
    let site_tiles: HashSet<(u16, u16)> = snapshot.sites.iter().map(|s| (s.x, s.y)).collect();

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
                    TileKind::Lamp => 'L',
                    TileKind::Helm => 'H',
                };
                if site_tiles.contains(&(x as u16, y as u16)) {
                    *cell = '%';
                }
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
            0 => '#',                            // Wall
            1 => '.',                            // Floor
            2 => '@',                            // Player
            3 | 9 | 10 => 'c',                   // Crew (generic, engineer, quartermaster)
            4 | 6 | 7 | 8 | 11 | 12 | 13 => '!', // Item (generic, wrench, ration, battery, steel sheet, cable coil, machine parts)
            5 => 'R',                            // Reactor
            _ => '?',                            // Unknown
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
    use crate::game::construction::Structure;
    use crate::game::Position;

    #[test]
    fn tick_blend_is_the_fraction_of_the_tick_gone() {
        assert_eq!(tick_blend(0, 100), 0);
        assert_eq!(tick_blend(25, 100), 16384);
        assert_eq!(tick_blend(100, 100), 65536);
        assert_eq!(tick_blend(500, 100), 65536);
        assert_eq!(tick_blend(5, 0), 65536, "a zero tick never divides by zero");
    }

    #[test]
    fn a_flying_ship_is_drawn_between_its_last_two_places() {
        let mut engine = GameEngine::new_demo_scene();
        let ship = GridId(1);
        engine.tick();
        let before = engine.grids.get(ship).unwrap().transform;
        // Move the ship by hand, as a tick of flight would.
        engine.grids.get_mut(ship).unwrap().previous_transform = before;
        engine.grids.get_mut(ship).unwrap().transform.x += 2 * 65536;
        // The player is on the station: the ship's layer glides.
        let pose_at = |engine: &mut GameEngine, t| {
            build_snapshot_blended(engine, t)
                .grids
                .others
                .iter()
                .find(|l| l.snapshot.width == crate::game::demo_scene::SHUTTLE_WIDTH as u32)
                .expect("ship layer")
                .pose
        };
        assert_eq!(pose_at(&mut engine, 0).x, before.x);
        assert_eq!(pose_at(&mut engine, 32768).x, before.x + 65536);
        assert_eq!(pose_at(&mut engine, 65536).x, before.x + 2 * 65536);
        assert_eq!(
            build_snapshot(&mut engine).grids.others[0].pose,
            pose_at(&mut engine, 65536)
        );
    }

    #[test]
    fn inventory_lines_empty() {
        let snapshot = RenderSnapshot {
            tiles: vec![],
            width: 10,
            height: 10,
            player_position: None,
            player_facing: None,
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![],
            ui: vec![],
            tile_states: vec![],
            inventory: vec![],
            ground_items: vec![],
            crew: vec![],
            power: PowerView::default(),
            atmos: AtmosView::default(),
            atmos_overlay: AtmosOverlayMode::default(),
            light: vec![],
            lighting_enabled: true,
            grids: Default::default(),
            sites: vec![],
            site_menu: vec![],
            faced_site: None,
            player_action: None,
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
            player_facing: None,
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
            atmos: AtmosView::default(),
            atmos_overlay: AtmosOverlayMode::default(),
            light: vec![],
            lighting_enabled: true,
            grids: Default::default(),
            sites: vec![],
            site_menu: vec![],
            faced_site: None,
            player_action: None,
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
            player_facing: None,
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![],
            ui: vec![],
            tile_states: vec![None, None, None],
            inventory: vec![],
            ground_items: vec![],
            crew: vec![],
            power: PowerView::default(),
            atmos: AtmosView::default(),
            atmos_overlay: AtmosOverlayMode::default(),
            light: vec![],
            lighting_enabled: true,
            grids: Default::default(),
            sites: vec![],
            site_menu: vec![],
            faced_site: None,
            player_action: None,
        };
        let grid = snapshot_to_grid(&snapshot);
        assert_eq!(grid, vec![vec![',', ' ', ':']]);
    }

    // --- Construction snapshot tests ---

    fn test_room_engine() -> GameEngine {
        GameEngine::new_with_test_room()
    }

    /// Player stands at (5, 5) facing down, so the faced tile is (5, 6).
    fn faced_tile_is_floor(engine: &GameEngine) -> bool {
        engine.player_position() == Some(Position::primary(5, 5))
            && engine.player_facing() == Some(crate::game::world::Facing::down())
            && engine.tile_map().tile(5, 6) == Some(TileKind::Floor)
    }

    fn row_by_label<'a>(menu: &'a [SiteMenuRow], label: &str) -> &'a SiteMenuRow {
        menu.iter()
            .find(|r| r.label == label)
            .expect("menu row {label} not found")
    }

    #[test]
    fn snapshot_site_menu_floor_labels_and_costs() {
        let mut engine = test_room_engine();
        assert!(faced_tile_is_floor(&engine));
        let snapshot = build_snapshot(&mut engine);
        let labels: Vec<String> = snapshot.site_menu.iter().map(|r| r.label.clone()).collect();
        assert_eq!(
            labels,
            vec![
                "Wall",
                "Door",
                "Airlock",
                "Machine",
                "Storage",
                "Cable",
                "Lamp",
                "Helm",
                "Deconstruct"
            ]
        );
        assert_eq!(
            row_by_label(&snapshot.site_menu, "Wall").cost,
            "1 Steel Sheet"
        );
        assert_eq!(
            row_by_label(&snapshot.site_menu, "Door").cost,
            "2 Steel Sheet"
        );
        assert_eq!(
            row_by_label(&snapshot.site_menu, "Airlock").cost,
            "2 Steel Sheet + 1 Machine Parts"
        );
        assert_eq!(
            row_by_label(&snapshot.site_menu, "Machine").cost,
            "1 Machine Parts"
        );
        assert_eq!(
            row_by_label(&snapshot.site_menu, "Storage").cost,
            "2 Steel Sheet"
        );
        assert_eq!(
            row_by_label(&snapshot.site_menu, "Cable").cost,
            "1 Cable Coil"
        );
        // Nothing affordable with an empty inventory.
        assert!(!row_by_label(&snapshot.site_menu, "Machine").affordable);
        assert!(!row_by_label(&snapshot.site_menu, "Wall").affordable);
    }

    #[test]
    fn snapshot_site_menu_affordable_after_pickup() {
        let mut engine = test_room_engine();
        // Give the player Steel Sheets, then Machine Parts.
        give_player_item(&mut engine, 4, 20);
        let snapshot = build_snapshot(&mut engine);
        assert!(!row_by_label(&snapshot.site_menu, "Machine").affordable);
        give_player_item(&mut engine, 6, 1);
        let snapshot = build_snapshot(&mut engine);
        assert!(row_by_label(&snapshot.site_menu, "Machine").affordable);
        assert!(row_by_label(&snapshot.site_menu, "Wall").affordable);
    }

    #[test]
    fn snapshot_site_menu_cancel_row_when_site_present() {
        let mut engine = test_room_engine();
        give_player_item(&mut engine, 4, 1);
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Build(Structure::Wall),
        });
        engine.tick();
        let snapshot = build_snapshot(&mut engine);
        assert_eq!(snapshot.site_menu.len(), 1);
        assert_eq!(snapshot.site_menu[0].label, "Cancel Wall");
        assert_eq!(snapshot.site_menu[0].cost, "");
        assert!(snapshot.site_menu[0].affordable);
        assert_eq!(snapshot.site_menu[0].command, PlayerCommand::CancelSite);
        // The faced site is reported for F3.
        // Progress is 1 because PlaceSite now auto-starts work (work runs after place_site in the same tick).
        assert_eq!(snapshot.faced_site, Some(("Wall".to_string(), 1)));
    }

    #[test]
    fn snapshot_site_menu_only_subfloor_on_bare_space() {
        let mut engine = test_room_engine();
        engine
            .tile_map_mut()
            .set_tile(5, 6, TileKind::Space)
            .expect("space tile in bounds");
        let snapshot = build_snapshot(&mut engine);
        let labels: Vec<String> = snapshot.site_menu.iter().map(|r| r.label.clone()).collect();
        assert_eq!(labels, vec!["Subfloor"]);
    }

    #[test]
    fn snapshot_site_menu_rows_listed_on_reactor_tile() {
        let mut engine = test_room_engine();
        // A reactor (decoration kind 1) stands on the faced floor tile.
        engine.spawn_with_id((
            Position::primary(5, 6),
            crate::game::world::Decoration { kind: 1 },
        ));
        let snapshot = build_snapshot(&mut engine);
        // Rows are still listed even though the simulation will ignore placement.
        let labels: Vec<String> = snapshot.site_menu.iter().map(|r| r.label.clone()).collect();
        assert_eq!(
            labels,
            vec![
                "Wall",
                "Door",
                "Airlock",
                "Machine",
                "Storage",
                "Cable",
                "Lamp",
                "Helm",
                "Deconstruct"
            ]
        );
    }

    #[test]
    fn snapshot_sites_and_faced_site() {
        let mut engine = test_room_engine();
        give_player_item(&mut engine, 4, 1);
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Build(Structure::Wall),
        });
        engine.tick();
        let snapshot = build_snapshot(&mut engine);
        assert_eq!(snapshot.sites.len(), 1);
        let site = &snapshot.sites[0];
        assert_eq!(site.x, 5);
        assert_eq!(site.y, 6);
        assert_eq!(site.label, "Wall");
        // Progress is 1 because PlaceSite now auto-starts work (work runs after place_site in the same tick).
        assert_eq!(site.progress, 1);
        assert!(!site.deconstruct);
        assert_eq!(snapshot.faced_site, Some(("Wall".to_string(), 1)));
    }

    #[test]
    fn snapshot_deconstruct_site_flag_and_label() {
        let mut engine = test_room_engine();
        engine
            .tile_map_mut()
            .set_tile(5, 6, TileKind::Wall)
            .expect("wall tile in bounds");
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Deconstruct,
        });
        engine.tick();
        let snapshot = build_snapshot(&mut engine);
        assert_eq!(snapshot.sites.len(), 1);
        let site = &snapshot.sites[0];
        assert_eq!(site.label, "Deconstruct");
        assert!(site.deconstruct);
        // Progress is 1 because PlaceSite now auto-starts work (work runs after place_site in the same tick).
        assert_eq!(snapshot.faced_site, Some(("Deconstruct".to_string(), 1)));
    }

    #[test]
    fn snapshot_terminal_percent_on_site_tile() {
        let mut engine = test_room_engine();
        give_player_item(&mut engine, 4, 1);
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Build(Structure::Wall),
        });
        engine.tick();
        let snapshot = build_snapshot(&mut engine);
        let grid = snapshot_to_grid(&snapshot);
        // Player '@' at (5, 5), site '%' at (5, 6).
        assert_eq!(grid[5][5], '@');
        assert_eq!(grid[6][5], '%');
    }

    /// Spawn an item stack on the player's tile and pick it up in one tick.
    fn give_player_item(engine: &mut GameEngine, item_type_id: u16, count: u16) {
        use crate::game::world::{PersistId, PlayerCommand, Position};
        let player = engine.player().expect("player");
        let pos = engine
            .ecs
            .get::<Position>(player)
            .copied()
            .expect("player position");
        let item = crate::game::items::item_of_kind(item_type_id, count);
        let entity = engine.spawn_with_id((pos, item));
        let pid = engine.ecs.get::<PersistId>(entity).expect("persist id").0;
        engine.enqueue(PlayerCommand::PickUp { item: pid, count });
        engine.tick();
    }
}
