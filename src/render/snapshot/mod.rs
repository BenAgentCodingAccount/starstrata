// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! RenderSnapshot: an engine-agnostic, read-only snapshot of simulation state
//! consumed by renderers.
//!
//! `build_snapshot` builds one from a `GameEngine` without mutating it.
//! Renderers (terminal, graphics) draw from this snapshot; they never touch
//! the engine directly.

pub mod air;
mod build;
mod cache;
mod cells;
mod coats;
mod dabs;
mod entities;
mod flung;
pub(crate) mod ghosts;
mod ground;
mod laid;
mod layers;
mod paint;
mod power;
mod screens;
mod site_menu;
mod stockpiles;
#[cfg(test)]
mod tests;
mod text;
mod veins;

pub use crate::game::view::{CrewDebug, GroundItemRow};
#[cfg(feature = "graphics")]
pub(crate) use build::person_layer;
pub use build::{
    afloat, build_snapshot, build_snapshot_blended, drop_row, faced_site_menu, faced_tile,
    inventory_rows, see_depths, tick_blend,
};
pub use cache::SnapshotCache;
pub use cells::{Cells, Shared};
pub use coats::TileCoat;
pub use dabs::Dab;
pub use entities::*;
pub use flung::FlungLayer;
pub use ghosts::Ghost;
pub use laid::LaidView;
pub use layers::{LayerOrders, SpriteLayers, MAX_LAYERS};
pub use paint::{ArtLook, Cell, TilePaint};
pub use screens::ScreenView;
pub use site_menu::site_menu_at;
pub use text::{inventory_lines, snapshot_to_grid};

use crate::game::power::NetworkPower;
use crate::game::world::{Heading, PlayerCommand, TileKind, TileShape, TileState};
use crate::game::{Defs, GridId, GridTransform, PlayerAction, PlayerActionKind};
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
    /// What the terminal view shows for it (`@`, `c`, `!`, `R`).
    pub glyph: char,
    pub position: (u32, u32),
    pub layer: u8,
    pub tint: Color,
    /// The entity's heading, which picks its image (see
    /// `HeadingImages::pick`). `Heading::S`, the default, for entities
    /// without one.
    pub heading: Heading,
    /// The tiles it covers, `(w, h)`: right of and up from `position`, as
    /// [`crate::game::objects`] has it (`(1, 1)` for anything but a
    /// multi-tile object such as the reactor). Its sprite is drawn over
    /// them, wherever its grid's turn puts them.
    pub footprint: (u8, u8),
    /// For a character, its sprites bottom to top (the body among them):
    /// [`SpriteLayers`]. Empty for anything drawn as its one `sprite`.
    pub layers: SpriteLayers,
    /// Where its head points while it lies down, in its grid's directions:
    /// drawn turned that way about the middle of its tile.
    pub lying: Option<Heading>,
    /// Where on its tile it is drawn.
    pub spot: crate::game::spots::Spot,
}

impl RenderEntity {
    /// The sprites to draw, bottom to top, all at its position: its
    /// layers, or just its `sprite` when it has none. A sprite the
    /// renderer has no image for is skipped (only a missing `sprite`
    /// draws the magenta stand-in).
    pub fn sprites(&self) -> &[SpriteId] {
        if self.layers.is_empty() {
            std::slice::from_ref(&self.sprite)
        } else {
            self.layers.as_slice()
        }
    }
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
            PlayerActionKind::BuildMaterial(id) => {
                let label = crate::game::SiteAction::BuildMaterial(id).label(defs);
                (format!("Building {label}"), false)
            }
            PlayerActionKind::Deconstruct(kind, material) => {
                let name = defs.tile_name_of(kind, material);
                (format!("Deconstructing {name}"), true)
            }
            PlayerActionKind::Repair(kind, material) => {
                let name = defs.tile_name_of(kind, material);
                (format!("Repairing {name}"), false)
            }
            PlayerActionKind::RepairObject(kind) => {
                let name = defs.decoration(kind).map_or("Object", |d| d.name.as_str());
                (format!("Repairing {name}"), false)
            }
            PlayerActionKind::Refit(host) => {
                let name = crate::game::view::crafting::host_name(defs, host);
                (format!("Changing parts: {name}"), false)
            }
            PlayerActionKind::BuildObject(kind) => {
                let name = defs.decoration(kind).map_or("Object", |d| d.name.as_str());
                (format!("Building {name}"), false)
            }
            PlayerActionKind::DeconstructObject(kind) => {
                let name = defs.decoration(kind).map_or("Object", |d| d.name.as_str());
                (format!("Deconstructing {name}"), true)
            }
            PlayerActionKind::Mount(kind) => {
                (format!("Building {}", defs.fixture(kind).name), false)
            }
            PlayerActionKind::Unmount(kind) => {
                (format!("Removing {}", defs.fixture(kind).name), true)
            }
            PlayerActionKind::Lay(kind) => (format!("Laying {}", defs.subfloor(kind).name), false),
            PlayerActionKind::TakeUp(kind) => {
                (format!("Taking up {}", defs.subfloor(kind).name), true)
            }
            PlayerActionKind::Treat(kind) => (format!("Using {}", defs.item_name(kind)), false),
            PlayerActionKind::Loot(kind) => (format!("Taking off {}", defs.item_name(kind)), true),
            PlayerActionKind::Refine(kind) => (format!("Refining {}", defs.item_name(kind)), false),
            PlayerActionKind::Fabricate(id) => {
                let name = defs.fabricator.recipe(id).map_or("", |r| r.name.as_str());
                (format!("Making {name}"), false)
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
    /// Work done, out of [`crate::game::construction::SITE_WORK`].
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

/// An inventory row for display: one carried item, in carried order
/// (hands, worn slots, then what is inside each, indented by `depth`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryRow {
    /// Row number (0-based) in carried order: number keys pick it.
    pub slot: u8,
    /// The item's `PersistId` (what `Drop` takes).
    pub id: u64,
    /// Item name (e.g., "Ration").
    pub name: String,
    /// Item count.
    pub count: u16,
    /// Containers it is inside (0 for one in a hand or worn).
    pub depth: u8,
}

impl InventoryRow {
    /// The row's text: `[1] Ration x5`, indented two spaces per `depth`.
    pub fn label(&self) -> String {
        let indent = "  ".repeat(usize::from(self.depth));
        format!("{indent}[{}] {} x{}", self.slot + 1, self.name, self.count)
    }
}

/// Read-only snapshot of everything a renderer needs to draw one frame.
///
/// Owns its tile data so renderers can borrow it freely for the duration of
/// a draw call without holding engine borrows across ticks.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RenderSnapshot {
    /// Tile grid, row-major, `width * height` cells.
    pub tiles: Cells<TileKind>,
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
    pub entities: Cells<RenderEntity>,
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
    /// What the player's body does to their sight (drawn by the GPU).
    pub vision: crate::render::vision::Vision,
    /// Tile states (doors/airlocks) row-major, same layout as `tiles`.
    /// `None` for tiles without state (floor, wall, etc.).
    pub tile_states: Cells<Option<TileState>>,
    /// Tile headings, row-major, same layout as `tiles`, for kinds drawn per
    /// heading (`sprite_per_heading` in their definition). Every other tile
    /// reads as the default, `Heading::S`, and so does a missing entry: an
    /// empty list means every tile is drawn at the default heading.
    pub headings: Cells<Heading>,
    /// Tile shapes, row-major like `tiles`: `None` for one that fills its
    /// square. Empty when every tile does.
    pub shapes: Cells<Option<TileShape>>,
    /// Player inventory rows for display: everything carried, in order.
    pub inventory: Vec<InventoryRow>,
    /// Item stacks on the player's tile, sorted by ascending id.
    pub ground_items: Vec<GroundItemRow>,
    /// Crew debug info for the F3 overlay and F4 path view.
    pub crew: Cells<CrewDebug>,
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
    pub light: Cells<u8>,
    /// The colour each tile's light is drawn in, row-major like `light`:
    /// the hue of the sources it came from (`crate::game::lighting::hue`,
    /// copied from the level's `LightMap`). Empty
    /// means white everywhere (every source is white). Drawing only.
    pub light_hue: Cells<[u8; 3]>,
    /// Lighting master toggle (F6). When `false`, every tile is drawn at
    /// level 15 (full brightness). Presentation state only, set by the
    /// graphics loop each frame.
    pub lighting_enabled: bool,
    /// Every other grid and the world, posed in this grid's frame.
    pub grids: GridLayers,
    /// The level of the grid this snapshot draws: the player's level, shown
    /// on the HUD.
    pub level: i16,
    /// How each ladder on the level is drawn, by `(x, y)`: which ends it
    /// joins (the levels above and below are not in the snapshot). A ladder
    /// missing here is drawn as [`LadderLook::Up`].
    pub ladders: std::collections::BTreeMap<(u32, u32), LadderLook>,
    /// The levels below this one that show through its holes, nearest
    /// first, at most [`SEE_BELOW_LEVELS`] (`docs/design/z-levels.md`,
    /// *Drawing*). Each is a layer of the same grid in the same tile
    /// coordinates, with this layer's `see_depth` and its own `depth`. Only
    /// the entities that can be seen are kept, and no sites. Empty in the
    /// layers themselves.
    pub below: Cells<RenderSnapshot>,
    /// How many levels below the drawn level this layer is: 0 for the
    /// drawn level. Each level down is drawn [`DEPTH_DIM`] light levels
    /// darker.
    pub depth: u8,
    /// How many levels down the view sees at each tile, row-major, same
    /// layout as `tiles`, shared by every layer of the stack: 0 where the
    /// drawn level's floor stops sight. Empty means 0 everywhere. A layer
    /// draws a tile only where this is at least its `depth`
    /// ([`Self::drawn_at`]); where it is greater, the tile shows the layer
    /// below ([`Self::sees_below`]).
    pub see_depth: Cells<u8>,
    /// Where the view down ends at a roof, row-major, shared by every
    /// layer like `see_depth`: the tile at that depth is a room seen
    /// through Space, drawn as its roof ([`Self::roof_at`]). Empty means
    /// no roofs.
    pub roofs: Cells<bool>,
    /// The subfloor layer: cables and the like laid under each tile, and
    /// which of them show ([`LaidView`]).
    pub laid: LaidView,
    /// The paint on this layer's floor, under what stands on it.
    pub paint: Cells<TilePaint>,
    /// What is laid over this layer's tiles, under the marks: glass,
    /// damage, a material's colour.
    pub coats: Cells<TileCoat>,
    /// What is planned or being built on this layer, over its marks.
    pub ghosts: Vec<Ghost>,
    /// Marks on this layer's tiles, drawn under people and things: bullet
    /// holes, blood (`render::shots`, put on by the window each frame).
    pub marks: Vec<Dab>,
    /// The pictures of this layer's wall screens, over its walls.
    pub screens: Cells<ScreenView>,
    /// Shots in the air and what they throw off, over every grid, in this
    /// grid's frame (the top snapshot only).
    pub shots: Vec<Dab>,
}

pub use crate::game::vertical::SEE_BELOW_LEVELS;

/// How many light levels darker each level below the drawn one is drawn.
pub const DEPTH_DIM: u8 = 4;

/// How a ladder is drawn, by the ladders it joins on the levels above and
/// below (`docs/design/z-levels.md`, *Drawing*).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LadderLook {
    /// The bottom end, or a ladder joining nothing: it rises to a hatch.
    #[default]
    Up,
    /// The top end: a hatch with the ladder going down.
    Down,
    /// The middle: through a hatch, both ways.
    Both,
}

impl LadderLook {
    /// The look of a ladder joining a ladder above (`up`) and below (`down`).
    pub const fn from_ends(up: bool, down: bool) -> Self {
        match (up, down) {
            (true, true) => LadderLook::Both,
            (false, true) => LadderLook::Down,
            _ => LadderLook::Up,
        }
    }
}

/// The grids other than the one a snapshot describes, and where the world
/// sits, all in the tile coordinates of the snapshot's own grid (the grid
/// the player is on).
///
/// Drawing everything in that frame is what makes the camera turn with a
/// free-flying ship the player is on. On a grid docked a quarter turn round,
/// the camera is turned back by [`Self::view_turn`] so the dock tree's
/// "up" stays at the top of the screen: every grid of a docked tree shares
/// one up (see `docs/design/grids.md`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GridLayers {
    /// The world (the space background) as seen from this grid.
    pub world_pose: GridTransform,
    /// Every other grid, in id order.
    pub others: Vec<GridLayer>,
    /// Which way is "up" for the sprites on this grid, as a binary angle in
    /// its own frame: the angle of the root of its dock tree, relative to
    /// this grid (0 unless it is docked to a turned root), eased while the
    /// grid swings to a new up. See [`GridLayer::sprite_up`].
    pub sprite_up: u16,
    /// This grid's id.
    pub id: GridId,
    /// Which way this grid's tiles stand up; see [`GridLayer::tile_up`].
    pub tile_up: u16,
    /// While this grid reorients; see [`GridLayer::tile_fade`].
    pub tile_fade: Option<TileFade>,
    /// What the possessed person sees of all the grids; the rest is hidden.
    /// `None` shows everything. Presentation state only, set by the window
    /// each frame ([`crate::render::sight`]).
    pub sight: Option<crate::render::sight::SightField>,
    /// Those adrift in space, by `PersistId`: each drawn as a grid of the
    /// one tile they fill, with nothing on it but them. (`id` means nothing
    /// for these.)
    pub adrift: Vec<GridLayer>,
    /// What was flung into space, by `PersistId`, drawn beneath all else.
    pub flung: Vec<FlungLayer>,
    /// While the possessed person drifts: where they are, and the up they
    /// see by.
    pub afloat: Option<Afloat>,
}

/// The view of someone adrift, in the tiles of the grid in view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Afloat {
    /// The middle of their body, in 1/65536 tiles.
    pub middle: (i64, i64),
    /// The camera's turn that keeps their up at the top of the screen.
    pub turn: u16,
}

impl Afloat {
    /// Where the camera goes to have them in the middle.
    pub fn camera(&self) -> (f32, f32) {
        let tiles = |v: i64| (v as f64 / crate::game::TRANSFORM_UNITS_PER_TILE as f64) as f32;
        (tiles(self.middle.0), tiles(self.middle.1))
    }
}

/// A grid's tiles as they stood before its "up" changed, fading out over
/// the new ones while it reorients (`render::reorient`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileFade {
    /// The up the tiles stood along before (binary angle, in the frame).
    pub from_up: u16,
    /// How strongly they still show, 255 at the start of the swing.
    pub alpha: u8,
}

impl GridLayers {
    /// The camera's turn (binary angle, clockwise on screen) that puts the
    /// player's dock tree's "up" at the top of the screen: 0 on a root
    /// grid, a quarter-turn multiple on a docked one, any angle adrift.
    pub fn view_turn(&self) -> u16 {
        match self.afloat {
            Some(afloat) => afloat.turn,
            None => self.sprite_up.wrapping_neg(),
        }
    }
}

/// One other grid: its own drawing data and where it sits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridLayer {
    /// Maps the layer's tile coordinates into the snapshot grid's
    /// coordinates.
    pub pose: GridTransform,
    /// The layer's tiles, light, air, entities and sites, in its own tile
    /// coordinates. Player, menu and UI fields are empty.
    pub snapshot: Shared<RenderSnapshot>,
    /// Which way is "up" for the sprites on this grid, as a binary angle in
    /// the snapshot grid's frame: the angle of the root of its dock tree.
    /// A free-flying ship's sprites turn with the ship; a ship docked a
    /// quarter turn round keeps its sprites upright to the station it is
    /// docked to. While the grid reorients after a dock or undock, the
    /// window eases this from the old up to the new (`render::reorient`).
    pub sprite_up: u16,
    /// The grid's id.
    pub id: GridId,
    /// Which way its tiles stand up in the frame: the tree's up, as
    /// `sprite_up` is once any swing is over (tiles keep to whole quarter
    /// turns from their grid, so they are never eased).
    pub tile_up: u16,
    /// While the grid reorients: its tiles as they stood before, drawn over
    /// the new ones and fading out.
    pub tile_fade: Option<TileFade>,
}

/// Atmosphere readout for a renderer, row-major, same layout as `tiles`.
///
/// `pressure_pa` is pressure in pascals (0 for tiles holding no air).
/// `temperature_ck` is temperature in hundredths of a kelvin (0 for tiles
/// holding no air).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AtmosView {
    /// Pressure in pascals per tile, row-major, `width * height` cells.
    pub pressure_pa: Cells<u32>,
    /// Temperature in hundredths of a kelvin per tile, row-major,
    /// `width * height` cells.
    pub temperature_ck: Cells<u32>,
    /// The pressure of oxygen, then of carbon dioxide, in pascals where the
    /// player stands (0 with no air). `None` with no player, or when not
    /// filled in (a test's snapshot).
    pub breath_pa: Option<(u32, u32)>,
    /// Where the air moves, per tile, row-major ([`air::air_look`]); empty
    /// when it is still everywhere. Drawing only.
    pub flow: Cells<[i8; 2]>,
    /// How thin the air is on each tile that holds it, 0 to 255, row-major
    /// ([`air::air_look`]); empty when none is. Drawing only.
    pub thin: Cells<u8>,
    /// How hot (to 127) or cold (to -127) the air is on each tile that
    /// holds it, past the comfortable band, row-major ([`air::air_look`]);
    /// empty when none is. Drawing only.
    pub heat: Cells<i8>,
}

/// Power readout for a renderer.
///
/// `unpowered_machines` lists every machine and refinery on the map that is not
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
    /// The power producers (reactors) on the level and how loaded each is
    /// ([`crate::game::view::GeneratorView`]), for effects.
    pub generators: Vec<crate::game::view::GeneratorView>,
    /// Every tile whose kind gives light but that does not shine now
    /// (unpowered or switched off), sorted by `(x, y)`: it does not glow.
    pub dark_lights: Vec<(u16, u16)>,
    /// The powered lights on the level and how loaded their networks are
    /// ([`crate::game::view::LightLoad`]): lights flicker on a strained one.
    pub light_loads: Vec<crate::game::view::LightLoad>,
}

impl RenderSnapshot {
    /// One tile of open space with `entities` on it, lit by the stars.
    fn open_space(entities: Vec<RenderEntity>) -> Self {
        RenderSnapshot {
            tiles: vec![TileKind::Space].into(),
            width: 1,
            height: 1,
            tile_states: vec![None].into(),
            light: vec![build::STARLIGHT].into(),
            entities: entities.into(),
            lighting_enabled: true,
            ..RenderSnapshot::default()
        }
    }

    /// The heading tile `(x, y)` is drawn at: its own for a kind drawn per
    /// heading, `Heading::S` for anything else or out of range.
    pub fn heading_at(&self, x: u32, y: u32) -> Heading {
        let idx = y as usize * self.width as usize + x as usize;
        self.headings.get(idx).copied().unwrap_or_default()
    }

    /// How many levels down the view sees at row-major index `idx` (see
    /// [`Self::see_depth`]).
    pub fn see_depth_at(&self, idx: usize) -> u8 {
        self.see_depth.get(idx).copied().unwrap_or(0)
    }

    /// Whether this layer draws the tile at row-major index `idx`: no
    /// floor above it in the stack hides it.
    pub fn drawn_at(&self, idx: usize) -> bool {
        self.see_depth_at(idx) >= self.depth
    }

    /// Whether this layer draws the tile at row-major index `idx` as a
    /// roof: the view stops at a roof on this layer.
    pub fn roof_at(&self, idx: usize) -> bool {
        self.roofs.get(idx) == Some(&true) && self.see_depth_at(idx) == self.depth
    }

    /// Whether the tile at row-major index `idx` shows the layer below it.
    pub fn sees_below(&self, idx: usize) -> bool {
        self.see_depth_at(idx) > self.depth
    }

    /// How the ladder at `(x, y)` is drawn ([`LadderLook::Up`] when not
    /// listed).
    pub fn ladder_look_at(&self, x: u32, y: u32) -> LadderLook {
        self.ladders.get(&(x, y)).copied().unwrap_or_default()
    }
}
