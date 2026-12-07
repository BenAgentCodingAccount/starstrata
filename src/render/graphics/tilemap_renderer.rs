// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Tilemap renderer: draws tiles from a [`RenderSnapshot`] into a
//! [`FrameBuffer`] using the [`Camera`] world-to-screen transform.
//!
//! Gated behind `#[cfg(feature = "graphics")]`.

use std::collections::HashSet;

#[cfg(feature = "graphics")]
use crate::game::world::{TileKind, TileState};
#[cfg(feature = "graphics")]
use crate::render::atmos_colors::{
    band_color, blend_over_opaque, tile_overlay_band, OVERLAY_ALPHA,
};
#[cfg(feature = "graphics")]
use crate::render::graphics::camera::Camera;
#[cfg(feature = "graphics")]
use crate::render::graphics::framebuffer::{Color, FrameBuffer};
#[cfg(feature = "graphics")]
use crate::render::graphics::sprite_loader::{
    draw_sprite_scaled_clipped, draw_sprite_to_rect, Sprite, SpriteLoader,
};
#[cfg(feature = "graphics")]
use crate::render::graphics_errors::GraphicsError;
#[cfg(feature = "graphics")]
use crate::render::lighting::{darken, effective_level, DarkenedCache, TintedCache, MAX_LEVEL};
#[cfg(feature = "graphics")]
use crate::render::snapshot::{RenderSnapshot, SiteView};

/// Visual style for a tile kind.
///
/// Each `TileKind` can have its own style. The style determines how the tile
/// is drawn: a solid color, or a more complex pattern like the `Plating`
/// style which draws a grid of lines at a regular interval.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg(feature = "graphics")]
pub enum TileStyle {
    /// Solid fill color.
    Solid(Color),
    /// Plating style: a base color with a regular grid of lines.
    ///
    /// The lines are 1px thick and drawn on tile edges where the tile
    /// coordinate is a multiple of `every`. Only drawn when the tile is
    /// at least 6px wide (to avoid busy patterns at low zoom).
    Plating {
        /// Base fill color.
        base: Color,
        /// Line color (drawn on tile edges at `every` interval).
        line: Color,
        /// Line spacing in tiles (every N tiles a line is drawn).
        every: u32,
    },
}

impl Default for TileStyle {
    fn default() -> Self {
        TileStyle::Solid(Color {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        })
    }
}

/// How a tile should appear: a tile kind plus, for doors and airlocks, their
/// dynamic state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileVisual {
    Wall,
    Floor,
    DoorClosed,
    DoorOpen,
    AirlockSealed,
    AirlockOpen,
    Machine,
    MachineOff,
    Storage,
    Cable,
    /// Ground underneath the floor.
    Ground,
    /// Open space (the void outside a station).
    Space,
    /// A subfloor layer under a floor.
    Subfloor,
    /// Lamp: a powered light source.
    Lamp,
    /// Helm: the console a pilot flies the grid from.
    Helm,
}

impl TileVisual {
    /// Every visual, in a fixed order used to index per-visual sprite storage.
    pub const ALL: [TileVisual; 15] = [
        TileVisual::Wall,
        TileVisual::Floor,
        TileVisual::DoorClosed,
        TileVisual::DoorOpen,
        TileVisual::AirlockSealed,
        TileVisual::AirlockOpen,
        TileVisual::Machine,
        TileVisual::MachineOff,
        TileVisual::Storage,
        TileVisual::Cable,
        TileVisual::Ground,
        TileVisual::Space,
        TileVisual::Subfloor,
        TileVisual::Lamp,
        TileVisual::Helm,
    ];

    /// The asset file name for this visual.
    pub fn file_name(self) -> &'static str {
        match self {
            TileVisual::Wall => "wall.png",
            TileVisual::Floor => "floor.png",
            TileVisual::DoorClosed => "door_closed.png",
            TileVisual::DoorOpen => "door_open.png",
            TileVisual::AirlockSealed => "airlock_sealed.png",
            TileVisual::AirlockOpen => "airlock_open.png",
            TileVisual::Machine => "machine.png",
            TileVisual::MachineOff => "machine_off.png",
            TileVisual::Storage => "storage.png",
            TileVisual::Cable => "cable.png",
            TileVisual::Ground => "ground.png",
            TileVisual::Space => "space.png",
            TileVisual::Subfloor => "subfloor.png",
            TileVisual::Lamp => "lamp.png",
            TileVisual::Helm => "helm.png",
        }
    }

    /// Index into a per-visual array, matching [`ALL`].
    pub const fn index(self) -> usize {
        match self {
            TileVisual::Wall => 0,
            TileVisual::Floor => 1,
            TileVisual::DoorClosed => 2,
            TileVisual::DoorOpen => 3,
            TileVisual::AirlockSealed => 4,
            TileVisual::AirlockOpen => 5,
            TileVisual::Machine => 6,
            TileVisual::MachineOff => 7,
            TileVisual::Storage => 8,
            TileVisual::Cable => 9,
            TileVisual::Ground => 10,
            TileVisual::Space => 11,
            TileVisual::Subfloor => 12,
            TileVisual::Lamp => 13,
            TileVisual::Helm => 14,
        }
    }
}

/// Pick the visual for a tile kind and optional state.
///
/// A door with no state counts as closed; an airlock with no state counts as
/// sealed — matching the previous style-selection rules.
pub fn tile_visual(kind: TileKind, state: Option<TileState>) -> TileVisual {
    match (kind, state) {
        (TileKind::Door, Some(TileState::Door { open: true })) => TileVisual::DoorOpen,
        (TileKind::Door, _) => TileVisual::DoorClosed,
        (TileKind::Airlock, Some(TileState::Airlock { sealed: false })) => TileVisual::AirlockOpen,
        (TileKind::Airlock, _) => TileVisual::AirlockSealed,
        (TileKind::Wall, _) => TileVisual::Wall,
        (TileKind::Floor, _) => TileVisual::Floor,
        (TileKind::Machine, _) => TileVisual::Machine,
        (TileKind::Storage, _) => TileVisual::Storage,
        (TileKind::Cable, _) => TileVisual::Cable,
        (TileKind::Ground, _) => TileVisual::Ground,
        (TileKind::Space, _) => TileVisual::Space,
        (TileKind::Subfloor, _) => TileVisual::Subfloor,
        (TileKind::Lamp, _) => TileVisual::Lamp,
        (TileKind::Helm, _) => TileVisual::Helm,
    }
}

/// Connection mask for a cable tile: which neighbours it connects to.
///
/// Bits: **N = 1, E = 2, S = 4, W = 8**. A bit is set when that side's
/// neighbour tile is in bounds and is `TileKind::Cable` or `TileKind::Machine`.
/// Machines count, so a cable visibly runs into the machine it feeds.
/// Diagonals never count. Out-of-bounds counts as not connected.
///
/// Read only `snapshot.tiles` / `width` / `height`. Render-only: changes
/// nothing in the simulation.
#[cfg(feature = "graphics")]
pub fn cable_mask(snapshot: &RenderSnapshot, x: u32, y: u32) -> u8 {
    let mut mask: u8 = 0;
    let width = snapshot.width;
    let height = snapshot.height;

    let connected = |nx: u32, ny: u32| -> bool {
        nx < width
            && ny < height
            && matches!(
                snapshot
                    .tiles
                    .get((ny as usize) * (width as usize) + (nx as usize)),
                Some(TileKind::Cable | TileKind::Machine | TileKind::Lamp)
            )
    };

    // N = 1
    if y > 0 && connected(x, y - 1) {
        mask |= 1;
    }
    // E = 2
    if let Some(nx) = x.checked_add(1) {
        if connected(nx, y) {
            mask |= 2;
        }
    }
    // S = 4
    if let Some(ny) = y.checked_add(1) {
        if connected(x, ny) {
            mask |= 4;
        }
    }
    // W = 8
    if x > 0 && connected(x - 1, y) {
        mask |= 8;
    }
    mask
}

/// File name for a cable variant sprite, given a connection mask.
///
/// Letters of the set bits are appended in the order n, e, s, w. Mask 0 is
/// `cable_none.png`. Example: mask 10 (E+W) → `cable_ew.png`.
#[cfg(feature = "graphics")]
pub fn cable_variant_file_name(mask: u8) -> String {
    let mut name = String::from("cable_");
    if mask & 1 != 0 {
        name.push('n');
    }
    if mask & 2 != 0 {
        name.push('e');
    }
    if mask & 4 != 0 {
        name.push('s');
    }
    if mask & 8 != 0 {
        name.push('w');
    }
    if name == "cable_" {
        name.push_str("none");
    }
    name.push_str(".png");
    name
}

/// Outline drawn round a construction site when `site.png` is missing: `#F1C40F`.
#[cfg(feature = "graphics")]
pub const SITE_OUTLINE: Color = Color {
    r: 241,
    g: 196,
    b: 15,
    a: 255,
};
/// Site progress bar colour for a build: `#2ECC71`.
#[cfg(feature = "graphics")]
pub const SITE_BUILD_BAR: Color = Color {
    r: 46,
    g: 204,
    b: 113,
    a: 255,
};
/// Site progress bar colour for a deconstruct: `#E67E22`.
#[cfg(feature = "graphics")]
pub const SITE_DECONSTRUCT_BAR: Color = Color {
    r: 230,
    g: 126,
    b: 34,
    a: 255,
};
/// Ticks a site's progress bar counts to (a full bar).
#[cfg(feature = "graphics")]
pub const SITE_BAR_TICKS: u32 = 20;

/// Draw construction site overlays and progress bars on top of the drawn
/// tiles, before entities are drawn.
///
/// Every site tile gets the optional `tiles/site.png` sprite, alpha-blended
/// over the tile. When that sprite is missing, a 1-pixel `#F1C40F` outline is
/// drawn around the tile instead. Along the bottom of each site tile a
/// progress bar is drawn: `full_w * progress / 20` wide, green for builds and
/// orange for deconstructs.
///
/// Returns an error if any blit rejects a rectangle extending past the
/// framebuffer bounds.
#[cfg(feature = "graphics")]
pub fn draw_site_overlays(
    sites: &[SiteView],
    camera: &Camera,
    fb: &mut FrameBuffer,
    site_overlay: Option<&Sprite>,
) -> Result<(), GraphicsError> {
    if sites.is_empty() {
        return Ok(());
    }

    let fb_w = fb.width() as i32;
    let fb_h = fb.height() as i32;

    let outline = SITE_OUTLINE;
    let build_bar = SITE_BUILD_BAR;
    let deconstruct_bar = SITE_DECONSTRUCT_BAR;

    for site in sites {
        let tx = site.x as f32;
        let ty = site.y as f32;
        let (screen_left, screen_top) = camera.world_to_screen(tx, ty);
        let (screen_right, screen_bottom) = camera.world_to_screen(tx + 1.0, ty + 1.0);

        let left = screen_left.round() as i32;
        let top = screen_top.round() as i32;
        let right = screen_right.round() as i32;
        let bottom = screen_bottom.round() as i32;

        // Cull tiles that do not overlap the framebuffer.
        if right <= 0 || bottom <= 0 || left >= fb_w || top >= fb_h {
            continue;
        }

        let draw_x = left.max(0) as u32;
        let draw_y = top.max(0) as u32;
        let end_x = right.min(fb_w) as u32;
        let end_y = bottom.min(fb_h) as u32;
        let clip_w = end_x.saturating_sub(draw_x);
        let clip_h = end_y.saturating_sub(draw_y);
        if clip_w == 0 || clip_h == 0 {
            continue;
        }
        let full_w = (right - left) as u32;
        let full_h = (bottom - top) as u32;

        // Overlay: site.png alpha-blended over the tile, else a 1px outline.
        // `draw_sprite_scaled_clipped` blends per-pixel alpha, so transparent
        // (alpha-0) pixels of site.png leave the tile underneath visible
        // instead of painting them black.
        if let Some(sprite) = site_overlay {
            let scale = full_w as f32 / sprite.width() as f32;
            draw_sprite_scaled_clipped(sprite, left, top, scale, fb, false)?;
        } else {
            fb.fill_rect(draw_x, draw_y, clip_w, 1, outline)?; // top edge
            fb.fill_rect(draw_x, end_y.saturating_sub(1), clip_w, 1, outline)?; // bottom edge
            fb.fill_rect(draw_x, draw_y, 1, clip_h, outline)?; // left edge
            fb.fill_rect(end_x.saturating_sub(1), draw_y, 1, clip_h, outline)?; // right edge
        }

        // Progress bar along the bottom of the tile.
        let bar_h = if full_h < 8 { 1 } else { 2 };
        let bar_w = full_w
            .saturating_mul(site.progress as u32)
            .saturating_div(SITE_BAR_TICKS);
        if bar_w > 0 && bar_h > 0 {
            let bar_color = if site.deconstruct {
                deconstruct_bar
            } else {
                build_bar
            };
            let mut bar_y = bottom - bar_h;
            let mut bar_h_u32 = bar_h as u32;
            if bar_y < 0 {
                bar_h_u32 = bar_h_u32.saturating_sub((-bar_y) as u32);
                bar_y = 0;
            }
            let bar_end_y = (bar_y + bar_h_u32 as i32).min(fb_h);
            bar_h_u32 = (bar_end_y - bar_y) as u32;
            if bar_h_u32 > 0 {
                let bar_end_x = (draw_x as i32 + bar_w as i32).min(end_x as i32);
                let bar_w_u32 = (bar_end_x - draw_x as i32) as u32;
                if bar_w_u32 > 0 {
                    fb.fill_rect(draw_x, bar_y as u32, bar_w_u32, bar_h_u32, bar_color)?;
                }
            }
        }
    }

    Ok(())
}

/// Draws tiles from a [`RenderSnapshot`] into a [`FrameBuffer`] using a
/// [`Camera`] world-to-screen transform.
///
/// Each tile is rendered according to its [`TileStyle`]. The visible world
/// region is obtained from [`Camera::view_rect`] and used to cull tiles
/// outside the viewport; only tiles whose screen rect overlaps the
/// framebuffer are drawn.
///
/// For doors and airlocks, the style depends on their dynamic state:
/// - Door: closed uses `styles[Door]`, open uses `door_open_style`
/// - Airlock: sealed uses `styles[Airlock]`, unsealed uses `airlock_unsealed_style`
#[derive(Debug)]
#[cfg(feature = "graphics")]
pub struct TilemapRenderer {
    /// Style for each tile kind (indexed by discriminant, 0..=9).
    styles: [TileStyle; 12],
    /// Style for open doors.
    door_open_style: TileStyle,
    /// Style for unsealed airlocks.
    airlock_unsealed_style: TileStyle,
    /// Optional sprite per [`TileVisual`], indexed by [`TileVisual::index`].
    /// When a visual has a sprite it is drawn instead of the color style.
    tile_sprites: [Option<Sprite>; TileVisual::ALL.len()],
    /// Optional per-variant cable sprite, indexed by connection mask (see
    /// [`cable_mask`]). Mask 0 is `cable_none.png`, mask 15 is `cable_nesw.png`,
    /// etc. When a variant is not loaded the renderer falls back to `cable.png`
    /// and then to the cable color style.
    cable_sprites: [Option<Sprite>; 16],
    /// Pre-darkened copies of each tile sprite, one per light level (0-15),
    /// built once when sprites load.
    tile_cache: DarkenedCache,
    /// Pre-darkened copies of each cable variant sprite, one per light level.
    cable_cache: DarkenedCache,
    /// F5 overlay-tinted copies of each tile sprite, one per overlay mode and
    /// band, built once when sprites load.
    tile_tint: TintedCache,
    /// F5 overlay-tinted copies of each cable variant sprite.
    cable_tint: TintedCache,
}

#[cfg(feature = "graphics")]
impl TilemapRenderer {
    /// Creates a new renderer with default color styles for all `TileKind`s:
    /// - Wall: Solid #28283C (40, 40, 60, 255)
    /// - Floor: Plating with base #DCD7C8 (220, 215, 200), line #C8C2B2 (200, 194, 178), every 2
    /// - Door (closed): Solid #B5651D (181, 101, 29, 255)
    /// - Airlock (sealed): Solid #C0392B (192, 57, 43, 255)
    /// - Machine: Solid #2E86C1 (46, 134, 193, 255)
    /// - Storage: Solid #7D6608 (125, 102, 8, 255)
    /// - Cable: Solid #F1C40F (241, 196, 15, 255)
    /// - Ground: Solid #6B5236 (107, 82, 54, 255)
    /// - Space: Solid #0B0D14 (11, 13, 20, 255)
    /// - Subfloor: Solid #3A3D44 (58, 61, 68, 255)
    /// - Lamp: Solid #F1C40F (241, 196, 15, 255)
    /// - Helm: Solid #50C8FF (80, 200, 255, 255)
    pub fn new() -> Self {
        Self {
            styles: [
                TileStyle::Solid(Color {
                    r: 40,
                    g: 40,
                    b: 60,
                    a: 255,
                }), // Wall
                TileStyle::Plating {
                    // Floor
                    base: Color {
                        r: 220,
                        g: 215,
                        b: 200,
                        a: 255,
                    },
                    line: Color {
                        r: 200,
                        g: 194,
                        b: 178,
                        a: 255,
                    },
                    every: 2,
                },
                TileStyle::Solid(Color {
                    r: 181,
                    g: 101,
                    b: 29,
                    a: 255,
                }), // Door (closed)
                TileStyle::Solid(Color {
                    r: 192,
                    g: 57,
                    b: 43,
                    a: 255,
                }), // Airlock (sealed)
                TileStyle::Solid(Color {
                    r: 46,
                    g: 134,
                    b: 193,
                    a: 255,
                }), // Machine
                TileStyle::Solid(Color {
                    r: 125,
                    g: 102,
                    b: 8,
                    a: 255,
                }), // Storage
                TileStyle::Solid(Color {
                    r: 241,
                    g: 196,
                    b: 15,
                    a: 255,
                }), // Cable
                TileStyle::Solid(Color {
                    r: 107,
                    g: 82,
                    b: 54,
                    a: 255,
                }), // Ground #6B5236
                TileStyle::Solid(Color {
                    r: 11,
                    g: 13,
                    b: 20,
                    a: 255,
                }), // Space #0B0D14
                TileStyle::Solid(Color {
                    r: 58,
                    g: 61,
                    b: 68,
                    a: 255,
                }), // Subfloor #3A3D44
                TileStyle::Solid(Color {
                    r: 241,
                    g: 196,
                    b: 15,
                    a: 255,
                }), // Lamp #F1C40F (brief-specified fallback colour)
                TileStyle::Solid(Color {
                    r: 80,
                    g: 200,
                    b: 255,
                    a: 255,
                }), // Helm #50C8FF
            ],
            // Additional styles for door/airlock states
            door_open_style: TileStyle::Solid(Color {
                r: 232,
                g: 201,
                b: 160,
                a: 255,
            }), // Door (open) #E8C9A0
            airlock_unsealed_style: TileStyle::Solid(Color {
                r: 241,
                g: 148,
                b: 138,
                a: 255,
            }), // Airlock (unsealed) #F1948A
            tile_sprites: std::array::from_fn(|_| None),
            cable_sprites: std::array::from_fn(|_| None),
            tile_cache: DarkenedCache::new(),
            cable_cache: DarkenedCache::new(),
            tile_tint: TintedCache::new(),
            cable_tint: TintedCache::new(),
        }
    }

    /// Sets the style for a specific tile kind.
    pub fn set_style(&mut self, kind: TileKind, style: TileStyle) {
        self.styles[kind as usize] = style;
    }

    /// Sets the style for open doors.
    pub fn set_door_open_style(&mut self, style: TileStyle) {
        self.door_open_style = style;
    }

    /// Sets the style for unsealed airlocks.
    pub fn set_airlock_unsealed_style(&mut self, style: TileStyle) {
        self.airlock_unsealed_style = style;
    }

    /// Loads a sprite for every [`TileVisual`] from `tiles_dir`, keyed by
    /// [`TileVisual::file_name`].
    ///
    /// A missing or unreadable file adds a warning and leaves that visual on
    /// its current color style. Never panics.
    ///
    /// Also loads the cable variant sprites from `tiles_dir/cable/`, one per
    /// connection mask (see [`cable_variant_file_name`]), indexed by mask into
    /// [`cable_sprites`].
    ///
    /// - If the `cable/` folder does not exist: no warnings (the art may not
    ///   be there yet).
    /// - If the folder exists: one warning per missing variant file, so a
    ///   misnamed file gets noticed.
    pub fn load_tile_sprites(&mut self, tiles_dir: &std::path::Path) -> Vec<String> {
        let mut warnings = Vec::new();
        for visual in TileVisual::ALL {
            let path = tiles_dir.join(visual.file_name());
            match SpriteLoader::load_sprite(&path) {
                Ok(sprite) => {
                    self.tile_sprites[visual.index()] = Some(sprite);
                }
                Err(_) => {
                    // `machine_off.png` is optional, and the three under-floor
                    // tile sprites (`ground.png`, `space.png`, `subfloor.png`)
                    // are optional too: the art is drawn separately and a
                    // missing file falls back to the color style with no
                    // warning. `lamp.png` is optional as well (the darkened
                    // lamp art is a later item), and so is `helm.png`.
                    if !matches!(
                        visual,
                        TileVisual::MachineOff
                            | TileVisual::Ground
                            | TileVisual::Space
                            | TileVisual::Subfloor
                            | TileVisual::Lamp
                            | TileVisual::Helm
                    ) {
                        warnings.push(format!("Failed to load tile sprite: {}", path.display()));
                    }
                }
            }
        }
        // Cable variant sprites, one per connection mask. The `cable/` folder
        // is optional: when it is absent there are no warnings.
        let cable_dir = tiles_dir.join("cable");
        if cable_dir.is_dir() {
            for mask in 0..16u8 {
                let name = cable_variant_file_name(mask);
                let path = cable_dir.join(&name);
                match SpriteLoader::load_sprite(&path) {
                    Ok(sprite) => {
                        self.cable_sprites[mask as usize] = Some(sprite);
                    }
                    Err(_) => {
                        warnings.push(format!("Failed to load tile sprite: {}", path.display()));
                    }
                }
            }
        }

        // Build the pre-darkened caches once the sprites are loaded, so
        // drawing can pick the copy for each tile's light level with no
        // per-pixel work.
        for visual in TileVisual::ALL {
            if let Some(sprite) = &self.tile_sprites[visual.index()] {
                self.tile_cache.register(visual.index(), sprite.clone());
                self.tile_tint.register(visual.index(), sprite);
            }
        }
        for mask in 0..16u8 {
            if let Some(sprite) = &self.cable_sprites[mask as usize] {
                self.cable_cache.register(mask as usize, sprite.clone());
                self.cable_tint.register(mask as usize, sprite);
            }
        }

        warnings
    }

    /// Sets the colors used for wall and floor tiles (backward compatible).
    /// For full control over all 7 tile kinds, use `set_style`.
    pub fn set_colors(&mut self, wall: Color, floor: Color) {
        self.styles[TileKind::Wall as usize] = TileStyle::Solid(wall);
        self.styles[TileKind::Floor as usize] = TileStyle::Solid(floor);
    }

    /// Draws all visible tiles from `snapshot` into `fb` using `camera`'s
    /// world-to-screen transform.
    ///
    /// The visible world region is obtained from [`Camera::view_rect`]. Each
    /// tile inside that region is mapped to screen space via
    /// [`Camera::world_to_screen`] and drawn with [`FrameBuffer::fill_rect`] or
    /// [`FrameBuffer::blend_rect`] for the Plating style. Tiles whose screen
    /// rect does not overlap the framebuffer are skipped.
    ///
    /// Tile rectangles are computed from **rounded integer edges** for
    /// seam-free rendering: the left edge of tile (tx, ty) is the rounded
    /// screen X of its left world edge, and the right edge is the rounded
    /// screen X of its right world edge. Neighboring tiles share an edge
    /// exactly (no gaps, no overlap) at any zoom level.
    ///
    /// Returns an error if any `fill_rect` or `blend_rect` call rejects a
    /// rectangle extending past the framebuffer bounds; the error is
    /// propagated rather than swallowed.
    pub fn draw(
        &self,
        snapshot: &RenderSnapshot,
        camera: &Camera,
        fb: &mut FrameBuffer,
    ) -> Result<(), GraphicsError> {
        self.draw_tiles(snapshot, camera, fb, None)
    }

    /// Draw only the tiles of one [`TilePass`] (see [`Self::draw`]).
    pub fn draw_pass(
        &self,
        snapshot: &RenderSnapshot,
        camera: &Camera,
        fb: &mut FrameBuffer,
        pass: TilePass,
    ) -> Result<(), GraphicsError> {
        self.draw_tiles(snapshot, camera, fb, Some(pass))
    }

    fn draw_tiles(
        &self,
        snapshot: &RenderSnapshot,
        camera: &Camera,
        fb: &mut FrameBuffer,
        pass: Option<TilePass>,
    ) -> Result<(), GraphicsError> {
        if snapshot.width == 0 || snapshot.height == 0 {
            return Ok(());
        }

        let (view_left, view_top, view_right, view_bottom) = camera.view_rect();

        let fb_w = fb.width() as f32;
        let fb_h = fb.height() as f32;

        // Tile coordinate range that could overlap the viewport, expanded by
        // one tile on each side to catch tiles straddling the view rect edge.
        let min_tx = view_left.floor() as i32 - 1;
        let max_tx = view_right.ceil() as i32;
        let min_ty = view_top.floor() as i32 - 1;
        let max_ty = view_bottom.ceil() as i32;

        // Clamp the iteration range to the snapshot grid bounds.
        let start_tx = min_tx.max(0) as u32;
        let end_tx = (max_tx as u32).min(snapshot.width);
        let start_ty = min_ty.max(0) as u32;
        let end_ty = (max_ty as u32).min(snapshot.height);

        // Set of unpowered machine (x, y) coords, built once per frame so the
        // per-tile lookup is O(1) instead of a search through the whole list.
        let unpowered = unpowered_machines(snapshot);

        for ty in start_ty..end_ty {
            for tx in start_tx..end_tx {
                // Compute tile screen rect from rounded integer edges for seam-free rendering.
                // Left edge of tile (tx, ty) in screen space:
                let left_world_x = tx as f32;
                let right_world_x = (tx + 1) as f32;
                let top_world_y = ty as f32;
                let bottom_world_y = (ty + 1) as f32;

                let (screen_left, screen_top) = camera.world_to_screen(left_world_x, top_world_y);
                let (screen_right, screen_bottom) =
                    camera.world_to_screen(right_world_x, bottom_world_y);

                // Round to integer pixel boundaries for seam-free rendering.
                let x = screen_left.round() as i32;
                let y = screen_top.round() as i32;
                let right_x = screen_right.round() as i32;
                let bottom_y = screen_bottom.round() as i32;

                // Cull tiles whose screen rect does not overlap the framebuffer.
                if right_x <= 0 || bottom_y <= 0 || x >= fb_w as i32 || y >= fb_h as i32 {
                    continue;
                }

                // Clip the tile's screen rect to the framebuffer bounds. Keep
                // the unclipped origin (x, y) and the full (unclipped) width
                // and height for sprite sampling: tiles cut off by the left/
                // top edge must still sample the correct part of the sprite.
                let draw_x = x.max(0) as u32;
                let draw_y = y.max(0) as u32;
                let end_x = right_x.min(fb_w as i32) as u32;
                let end_y = bottom_y.min(fb_h as i32) as u32;

                let clip_w = end_x.saturating_sub(draw_x);
                let clip_h = end_y.saturating_sub(draw_y);
                if clip_w == 0 || clip_h == 0 {
                    continue;
                }

                let full_w = (right_x - x) as u32;
                let full_h = (bottom_y - y) as u32;

                let look = self.tile_look(snapshot, tx, ty, &unpowered);
                if pass.is_some_and(|p| !p.wants(snapshot, tx, ty, &look)) {
                    continue;
                }
                let (level, band, mode) = (look.level, look.band, snapshot.atmos_overlay);
                // How a fill colour is shaded: blended with the band colour
                // when tinted, otherwise darkened by the light level.
                let shade = |c: Color| look.shade(c, mode);

                match look.source {
                    TileSource::Sprite(slot) => {
                        // A tinted tile draws its pre-tinted copy; an untinted
                        // one its darkened copy (level 15 is the original).
                        let (tinted, sprite) = match slot {
                            SpriteSlot::Cable(mask) => {
                                let m = mask as usize;
                                let tinted = band.and_then(|b| self.cable_tint.get(m, mode, b));
                                let sprite = tinted.or_else(|| {
                                    self.cable_cache
                                        .get(m, level)
                                        .or(self.cable_sprites[m].as_ref())
                                });
                                (tinted, sprite)
                            }
                            SpriteSlot::Tile(visual) => {
                                let i = visual.index();
                                let tinted = band.and_then(|b| self.tile_tint.get(i, mode, b));
                                let sprite = tinted.or_else(|| {
                                    self.tile_cache
                                        .get(i, level)
                                        .or(self.tile_sprites[i].as_ref())
                                });
                                (tinted, sprite)
                            }
                        };
                        if let Some(sprite) = sprite {
                            draw_sprite_to_rect(sprite, x, y, full_w, full_h, fb)?;
                            if tinted.is_none() {
                                tint_uncached(fb, band, mode, draw_x, draw_y, clip_w, clip_h);
                            }
                        }
                    }
                    TileSource::Style(style) => {
                        let darkened = shade(style.base());
                        match style {
                            TileStyle::Solid(_) => {
                                fb.fill_rect(draw_x, draw_y, clip_w, clip_h, darkened)?;
                            }
                            TileStyle::Plating { line, every, .. } => {
                                fb.fill_rect(draw_x, draw_y, clip_w, clip_h, darkened)?;
                                // Only draw lines if tile is large enough (>= 6px).
                                if clip_w >= 6 && clip_h >= 6 {
                                    if ty.is_multiple_of(every) {
                                        fb.fill_rect(draw_x, draw_y, clip_w, 1, shade(line))?;
                                    }
                                    if tx.is_multiple_of(every) {
                                        fb.fill_rect(draw_x, draw_y, 1, clip_h, shade(line))?;
                                    }
                                }
                            }
                        }
                    }
                }

                if look.dim {
                    fb.blend_rect(
                        draw_x as i32,
                        draw_y as i32,
                        clip_w,
                        clip_h,
                        MACHINE_OFF_DIM,
                    );
                }
            }
        }

        Ok(())
    }
}

#[cfg(feature = "graphics")]
impl TilemapRenderer {
    /// Use `sprite` for a tile visual (replacing any loaded one), with its
    /// darkened and tinted copies.
    pub fn set_tile_sprite(&mut self, visual: TileVisual, sprite: Sprite) {
        self.tile_cache.register(visual.index(), sprite.clone());
        self.tile_tint.register(visual.index(), &sprite);
        self.tile_sprites[visual.index()] = Some(sprite);
    }

    /// The loaded sprite for a tile visual, if any.
    pub fn tile_sprite(&self, visual: TileVisual) -> Option<&Sprite> {
        self.tile_sprites[visual.index()].as_ref()
    }

    /// The loaded cable variant sprite for a connection mask (0-15), if any.
    pub fn cable_sprite(&self, mask: u8) -> Option<&Sprite> {
        self.cable_sprites
            .get(mask as usize)
            .and_then(|s| s.as_ref())
    }

    /// The Space fallback colour (no `space.png`) at light `level`: the
    /// colour of the space background when it has no sprite.
    pub fn space_color(&self, level: u8) -> Color {
        crate::render::lighting::darken(self.styles[TileKind::Space as usize].base(), level)
    }

    /// Decide how tile `(tx, ty)` of `snapshot` looks: which sprite or colour
    /// style it draws with, its light level and its F5 overlay band.
    ///
    /// This is the single set of tile drawing rules; the CPU and GPU
    /// renderers both draw from it. `unpowered` holds the coordinates of
    /// unpowered machines (see [`unpowered_machines`]).
    ///
    /// - A cable uses the variant sprite for its connection mask, else
    ///   `cable.png`, else the cable colour.
    /// - An unpowered machine uses `machine_off.png`; without it, the machine's
    ///   normal look with a dark overlay (`dim`).
    /// - Any other tile uses its visual's sprite, else its colour style (doors
    ///   and airlocks by state).
    /// - A tile tinted by the F5 overlay is drawn unlit (level 15).
    pub fn tile_look(
        &self,
        snapshot: &RenderSnapshot,
        tx: u32,
        ty: u32,
        unpowered: &HashSet<(u32, u32)>,
    ) -> TileLook {
        let idx = (ty as usize) * (snapshot.width as usize) + (tx as usize);
        let kind = snapshot.tiles.get(idx).copied().unwrap_or(TileKind::Floor);
        let state = snapshot.tile_states.get(idx).and_then(|s| *s);

        // Light level; lighting off (F6) draws every tile at level 15.
        let level = effective_level(
            snapshot.lighting_enabled,
            snapshot.light.get(idx).copied().unwrap_or(MAX_LEVEL),
        );
        let band = tile_overlay_band(
            snapshot.atmos_overlay,
            kind,
            state,
            snapshot.atmos.pressure_pa.get(idx).copied().unwrap_or(0),
            snapshot.atmos.temperature_ck.get(idx).copied().unwrap_or(0),
        );
        let level = if band.is_some() { MAX_LEVEL } else { level };

        if kind == TileKind::Cable {
            let mask = cable_mask(snapshot, tx, ty);
            if self.cable_sprites[mask as usize].is_some() {
                return TileLook {
                    source: TileSource::Sprite(SpriteSlot::Cable(mask)),
                    level,
                    band,
                    dim: false,
                };
            }
        }

        let mut visual = tile_visual(kind, state);
        if kind == TileKind::Machine && unpowered.contains(&(tx, ty)) {
            visual = TileVisual::MachineOff;
        }
        // Without `machine_off.png`, an unpowered machine draws its normal
        // look under a dark overlay.
        let dim = visual == TileVisual::MachineOff
            && self.tile_sprites[TileVisual::MachineOff.index()].is_none();
        let base_visual = if dim { TileVisual::Machine } else { visual };

        let source = if self.tile_sprites[base_visual.index()].is_some() {
            TileSource::Sprite(SpriteSlot::Tile(base_visual))
        } else if dim {
            TileSource::Style(self.styles[TileKind::Machine as usize])
        } else {
            TileSource::Style(match (kind, state) {
                (TileKind::Door, Some(TileState::Door { open: true })) => self.door_open_style,
                (TileKind::Airlock, Some(TileState::Airlock { sealed: false })) => {
                    self.airlock_unsealed_style
                }
                _ => self.styles[kind as usize],
            })
        };
        TileLook {
            source,
            level,
            band,
            dim,
        }
    }
}

/// The overlay drawn over an unpowered machine that has no
/// `machine_off.png`: black at alpha 140.
#[cfg(feature = "graphics")]
pub const MACHINE_OFF_DIM: Color = Color {
    r: 0,
    g: 0,
    b: 0,
    a: 140,
};

/// The light level of empty space: unlit, or full when lighting is off.
/// The space background is drawn at this level.
pub fn background_level(lighting_enabled: bool) -> u8 {
    effective_level(lighting_enabled, 0)
}

/// Which tiles a drawing pass covers. Frames draw lit space before any
/// grid's solid tiles, so a grid beside a lit window is never hidden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TilePass {
    /// Space tiles that look different from the space background (lit, or
    /// tinted by the overlay). Unlit space is left to the background.
    LitSpace,
    /// Every tile that is not Space.
    Solid,
}

impl TilePass {
    /// Whether tile `(tx, ty)`, which looks like `look`, is drawn in this
    /// pass.
    pub fn wants(self, snapshot: &RenderSnapshot, tx: u32, ty: u32, look: &TileLook) -> bool {
        let idx = ty as usize * snapshot.width as usize + tx as usize;
        let is_space = snapshot.tiles.get(idx) == Some(&TileKind::Space);
        match self {
            TilePass::Solid => !is_space,
            TilePass::LitSpace => {
                is_space
                    && (look.level != background_level(snapshot.lighting_enabled)
                        || look.band.is_some())
            }
        }
    }
}

/// Coordinates of the unpowered machines in `snapshot`, for
/// [`TilemapRenderer::tile_look`].
#[cfg(feature = "graphics")]
pub fn unpowered_machines(snapshot: &RenderSnapshot) -> HashSet<(u32, u32)> {
    snapshot
        .power
        .unpowered_machines
        .iter()
        .map(|&(x, y)| (x as u32, y as u32))
        .collect()
}

/// Which loaded sprite a tile draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg(feature = "graphics")]
pub enum SpriteSlot {
    /// A tile visual's sprite.
    Tile(TileVisual),
    /// The cable variant sprite for a connection mask.
    Cable(u8),
}

/// What a tile is drawn from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg(feature = "graphics")]
pub enum TileSource {
    /// A loaded sprite.
    Sprite(SpriteSlot),
    /// A colour style (no sprite is loaded for it).
    Style(TileStyle),
}

/// How one tile looks: see [`TilemapRenderer::tile_look`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg(feature = "graphics")]
pub struct TileLook {
    /// Sprite or colour style.
    pub source: TileSource,
    /// Light level 0-15 (15 when tinted by the overlay).
    pub level: u8,
    /// F5 overlay band, or `None` when the tile is not tinted.
    pub band: Option<u8>,
    /// Draw [`MACHINE_OFF_DIM`] over the tile.
    pub dim: bool,
}

#[cfg(feature = "graphics")]
impl TileLook {
    /// Shade a fill colour for this tile: blended with the overlay band
    /// colour when tinted, otherwise darkened by the light level.
    pub fn shade(&self, c: Color, mode: crate::render::atmos_colors::AtmosOverlayMode) -> Color {
        match self.band {
            Some(b) => {
                let (r, g, b) =
                    blend_over_opaque((c.r, c.g, c.b), band_color(mode, b), OVERLAY_ALPHA);
                Color { r, g, b, a: c.a }
            }
            None => darken(c, self.level),
        }
    }
}

#[cfg(feature = "graphics")]
impl TileStyle {
    /// The style's fill colour (the base colour for plating).
    pub fn base(self) -> Color {
        match self {
            TileStyle::Solid(color) => color,
            TileStyle::Plating { base, .. } => base,
        }
    }
}

/// Tint a drawn tile the slow way, with a per-pixel blend. Used only for a
/// sprite that has no tinted copy (a sprite set without
/// [`TilemapRenderer::load_tile_sprites`]); does nothing when `band` is
/// `None`.
#[cfg(feature = "graphics")]
fn tint_uncached(
    fb: &mut FrameBuffer,
    band: Option<u8>,
    mode: crate::render::atmos_colors::AtmosOverlayMode,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
) {
    if let Some(b) = band {
        let (r, g, b) = band_color(mode, b);
        fb.tint_rect(
            x as i32,
            y as i32,
            w,
            h,
            Color { r, g, b, a: 255 },
            OVERLAY_ALPHA,
        );
    }
}

#[cfg(feature = "graphics")]
impl Default for TilemapRenderer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(all(feature = "graphics", test))]
mod tests {
    use super::*;
    use crate::game::GameEngine;
    use crate::render::atmos_colors::{AtmosOverlayMode, VACUUM_BAND};
    use crate::render::snapshot::{build_snapshot, AtmosView, PowerView};
    use image::save_buffer;
    use std::path::PathBuf;
    use tempfile::tempdir;

    #[test]
    fn tile_visual_covers_all_nine_visuals() {
        assert_eq!(tile_visual(TileKind::Wall, None), TileVisual::Wall);
        assert_eq!(tile_visual(TileKind::Floor, None), TileVisual::Floor);
        // A door with no state counts as closed.
        assert_eq!(tile_visual(TileKind::Door, None), TileVisual::DoorClosed);
        assert_eq!(
            tile_visual(TileKind::Door, Some(TileState::Door { open: false })),
            TileVisual::DoorClosed
        );
        assert_eq!(
            tile_visual(TileKind::Door, Some(TileState::Door { open: true })),
            TileVisual::DoorOpen
        );
        // An airlock with no state counts as sealed.
        assert_eq!(
            tile_visual(TileKind::Airlock, None),
            TileVisual::AirlockSealed
        );
        assert_eq!(
            tile_visual(TileKind::Airlock, Some(TileState::Airlock { sealed: true })),
            TileVisual::AirlockSealed
        );
        assert_eq!(
            tile_visual(
                TileKind::Airlock,
                Some(TileState::Airlock { sealed: false })
            ),
            TileVisual::AirlockOpen
        );
        assert_eq!(tile_visual(TileKind::Machine, None), TileVisual::Machine);
        assert_eq!(tile_visual(TileKind::Storage, None), TileVisual::Storage);
        assert_eq!(tile_visual(TileKind::Cable, None), TileVisual::Cable);

        // Every visual has a distinct file name and a valid index.
        let mut names = std::collections::HashSet::new();
        for (i, visual) in TileVisual::ALL.iter().enumerate() {
            assert_eq!(visual.index(), i, "index must match position in ALL");
            assert!(!visual.file_name().is_empty());
            assert!(names.insert(visual.file_name()));
        }
        assert_eq!(names.len(), TileVisual::ALL.len());
    }

    #[test]
    fn load_tile_sprites_real_assets_no_warnings() {
        let assets_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/sprites/tiles");
        let mut renderer = TilemapRenderer::new();
        let warnings = renderer.load_tile_sprites(&assets_root);
        assert!(
            warnings.is_empty(),
            "real tile sprites should load without warnings: {warnings:?}"
        );
        // Every original tile visual should have a sprite from the real
        // assets. The three under-floor sprites (ground, space, subfloor) are
        // optional and not part of the art pack yet, so they may be absent.
        for visual in [
            TileVisual::Wall,
            TileVisual::Floor,
            TileVisual::DoorClosed,
            TileVisual::DoorOpen,
            TileVisual::AirlockSealed,
            TileVisual::AirlockOpen,
            TileVisual::Machine,
            TileVisual::MachineOff,
            TileVisual::Storage,
            TileVisual::Cable,
        ] {
            assert!(
                renderer.tile_sprites[visual.index()].is_some(),
                "{} sprite should be loaded",
                visual.file_name()
            );
        }
    }

    #[test]
    fn load_tile_sprites_missing_dir_nine_warnings_no_panic() {
        let missing = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("does_not_exist_tiles");
        let mut renderer = TilemapRenderer::new();
        let warnings = renderer.load_tile_sprites(&missing);
        // `machine_off.png`, `ground.png`, `space.png`, `subfloor.png`,
        // `lamp.png` and `helm.png` are optional, so a missing directory
        // warns once per required visual (all of `ALL` except those six).
        assert_eq!(
            warnings.len(),
            TileVisual::ALL.len() - 6,
            "missing directory warns once per required visual"
        );
        // No sprite should be loaded; all tiles fall back to their color style.
        for visual in TileVisual::ALL {
            assert!(
                renderer.tile_sprites[visual.index()].is_none(),
                "{} sprite should remain empty",
                visual.file_name()
            );
        }
    }

    fn red_sprite() -> Sprite {
        Sprite::new_test(16, 16, 255, 0, 0, 255)
    }

    fn blue_sprite() -> Sprite {
        Sprite::new_test(16, 16, 0, 0, 255, 255)
    }

    fn floor_snapshot() -> RenderSnapshot {
        RenderSnapshot {
            tiles: vec![TileKind::Floor],
            width: 1,
            height: 1,
            player_position: None,
            player_facing: None,
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![],
            ui: Vec::new(),
            tile_states: vec![None],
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
        }
    }

    fn door_snapshot(open: bool) -> RenderSnapshot {
        RenderSnapshot {
            tiles: vec![TileKind::Door],
            width: 1,
            height: 1,
            player_position: None,
            player_facing: None,
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![],
            ui: Vec::new(),
            tile_states: vec![Some(TileState::Door { open })],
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
        }
    }

    fn camera_zoom_16() -> Camera {
        let mut camera = Camera::new(32, 32);
        camera.set_position(0.0, 0.0);
        camera.set_zoom(16.0);
        camera
    }

    #[test]
    fn floor_sprite_fills_tile_rect_at_zoom_16() {
        let mut renderer = TilemapRenderer::new();
        renderer.tile_sprites[TileVisual::Floor.index()] = Some(red_sprite());
        let snapshot = floor_snapshot();
        let camera = camera_zoom_16();
        let mut fb = FrameBuffer::new(32, 32).unwrap();
        renderer.draw(&snapshot, &camera, &mut fb).unwrap();
        let red = Color {
            r: 255,
            g: 0,
            b: 0,
            a: 255,
        };
        assert_eq!(fb.pixel(24, 24), Some(red));
        assert_eq!(fb.pixel(17, 17), Some(red));
        assert_eq!(fb.pixel(30, 17), Some(red));
        assert_eq!(fb.pixel(17, 30), Some(red));
        assert_eq!(fb.pixel(30, 30), Some(red));
        assert_ne!(fb.pixel(15, 15), Some(red));
    }

    /// One-tile snapshot with standard air at 20 °C, dark (light level 0),
    /// with the given tile kind and overlay mode.
    fn overlay_snapshot(kind: TileKind, mode: AtmosOverlayMode) -> RenderSnapshot {
        RenderSnapshot {
            tiles: vec![kind],
            atmos: AtmosView {
                pressure_pa: vec![101_325],
                temperature_ck: vec![29_315],
            },
            atmos_overlay: mode,
            light: vec![0],
            ..floor_snapshot()
        }
    }

    fn draw_centre(renderer: &TilemapRenderer, snapshot: &RenderSnapshot) -> Color {
        let mut fb = FrameBuffer::new(32, 32).unwrap();
        renderer.draw(snapshot, &camera_zoom_16(), &mut fb).unwrap();
        fb.pixel(24, 24).expect("tile centre pixel")
    }

    fn blended(base: (u8, u8, u8), mode: AtmosOverlayMode, band: u8) -> Color {
        let (r, g, b) = blend_over_opaque(base, band_color(mode, band), OVERLAY_ALPHA);
        Color { r, g, b, a: 255 }
    }

    fn assert_close(actual: Color, expected: Color, what: &str) {
        let close = |a: u8, b: u8| a.abs_diff(b) <= 1;
        assert!(
            close(actual.r, expected.r)
                && close(actual.g, expected.g)
                && close(actual.b, expected.b),
            "{what}: {actual:?} not within 1 of {expected:?}"
        );
    }

    #[test]
    fn overlay_pressure_tints_colour_floor_unlit() {
        // A dark (level 0) floor under the pressure overlay is drawn unlit:
        // its fill colour blended once with the blue band colour.
        let renderer = TilemapRenderer::new();
        let snapshot = overlay_snapshot(TileKind::Floor, AtmosOverlayMode::Pressure);
        let expected = blended((220, 215, 200), AtmosOverlayMode::Pressure, 0);
        assert_eq!(draw_centre(&renderer, &snapshot), expected);
    }

    #[test]
    fn overlay_temperature_tints_colour_floor_green() {
        let renderer = TilemapRenderer::new();
        let snapshot = overlay_snapshot(TileKind::Floor, AtmosOverlayMode::Temperature);
        // 20 °C is band 5, the green #5CBF4E.
        let expected = blended((220, 215, 200), AtmosOverlayMode::Temperature, 5);
        assert_eq!(draw_centre(&renderer, &snapshot), expected);
    }

    #[test]
    fn overlay_floor_sprite_draws_tinted_copy() {
        // A floor with a sprite draws its pre-tinted copy for the band.
        let mut renderer = TilemapRenderer::new();
        renderer.tile_sprites[TileVisual::Floor.index()] = Some(red_sprite());
        renderer
            .tile_tint
            .register(TileVisual::Floor.index(), &red_sprite());
        let snapshot = overlay_snapshot(TileKind::Floor, AtmosOverlayMode::Pressure);
        let expected = blended((255, 0, 0), AtmosOverlayMode::Pressure, 0);
        assert_eq!(draw_centre(&renderer, &snapshot), expected);
    }

    #[test]
    fn overlay_sprite_without_tinted_copy_still_tints() {
        // A sprite set without `load_tile_sprites` has no tinted copy: it
        // falls back to drawing the sprite and tinting it per pixel.
        let mut renderer = TilemapRenderer::new();
        renderer.tile_sprites[TileVisual::Floor.index()] = Some(red_sprite());
        let snapshot = overlay_snapshot(TileKind::Floor, AtmosOverlayMode::Pressure);
        let expected = blended((255, 0, 0), AtmosOverlayMode::Pressure, 0);
        assert_close(draw_centre(&renderer, &snapshot), expected, "uncached tint");
    }

    #[test]
    fn overlay_leaves_wall_unchanged_and_lit() {
        // Walls hold no air: under the overlay they draw exactly as with the
        // overlay off, darkened by their light level.
        let renderer = TilemapRenderer::new();
        let on = overlay_snapshot(TileKind::Wall, AtmosOverlayMode::Pressure);
        let off = overlay_snapshot(TileKind::Wall, AtmosOverlayMode::Off);
        let wall_off = draw_centre(&renderer, &off);
        assert_eq!(draw_centre(&renderer, &on), wall_off);
        let wall_full = draw_centre(
            &renderer,
            &RenderSnapshot {
                light: vec![15],
                ..off.clone()
            },
        );
        assert_ne!(
            wall_off, wall_full,
            "the wall is still lit (dark at level 0)"
        );
    }

    #[test]
    fn overlay_space_gets_vacuum_band() {
        let renderer = TilemapRenderer::new();
        let mut snapshot = overlay_snapshot(TileKind::Space, AtmosOverlayMode::Pressure);
        snapshot.atmos.pressure_pa[0] = 0;
        let base = match renderer.styles[TileKind::Space as usize] {
            TileStyle::Solid(c) | TileStyle::Plating { base: c, .. } => (c.r, c.g, c.b),
        };
        let expected = blended(base, AtmosOverlayMode::Pressure, VACUUM_BAND);
        assert_eq!(draw_centre(&renderer, &snapshot), expected);
    }

    #[test]
    fn overlay_off_draws_as_without_atmosphere_data() {
        // With the overlay off, atmosphere data changes nothing.
        let mut renderer = TilemapRenderer::new();
        renderer.tile_sprites[TileVisual::Floor.index()] = Some(red_sprite());
        renderer
            .tile_tint
            .register(TileVisual::Floor.index(), &red_sprite());
        let with_air = overlay_snapshot(TileKind::Floor, AtmosOverlayMode::Off);
        let without = RenderSnapshot {
            light: vec![0],
            ..floor_snapshot()
        };
        assert_eq!(
            draw_centre(&renderer, &with_air),
            draw_centre(&renderer, &without)
        );
    }

    #[test]
    fn overlay_real_floor_sprite_is_tinted_original() {
        // With the real tile art, a tinted floor's centre pixel is the
        // original floor sprite's pixel blended with the band colour.
        let mut renderer = TilemapRenderer::new();
        let tiles_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join("sprites")
            .join("tiles");
        renderer.load_tile_sprites(&tiles_dir);
        let original = renderer.tile_sprites[TileVisual::Floor.index()]
            .clone()
            .expect("floor.png loads");
        let mut fb = FrameBuffer::new(32, 32).unwrap();
        let plain = RenderSnapshot {
            light: vec![15],
            ..floor_snapshot()
        };
        renderer.draw(&plain, &camera_zoom_16(), &mut fb).unwrap();
        let base = fb.pixel(24, 24).unwrap();
        let tinted = draw_centre(
            &renderer,
            &overlay_snapshot(TileKind::Floor, AtmosOverlayMode::Pressure),
        );
        let expected = blended((base.r, base.g, base.b), AtmosOverlayMode::Pressure, 0);
        assert_close(tinted, expected, "real floor tinted");
        assert_eq!(original.width(), 16);
    }

    #[test]
    fn floor_tile_level_0_draws_darkened() {
        // A floor tile at level 0 draws darkened (darken(floor base, 0)).
        let snapshot = RenderSnapshot {
            light: vec![0],
            ..floor_snapshot()
        };
        let renderer = TilemapRenderer::new();
        let mut fb = FrameBuffer::new(32, 32).unwrap();
        let camera = camera_zoom_16();
        renderer.draw(&snapshot, &camera, &mut fb).unwrap();
        // Floor base #DCD7C8 = (220,215,200), darkened at level 0.
        let floor_base = Color {
            r: 220,
            g: 215,
            b: 200,
            a: 255,
        };
        let expected = Color {
            r: 12,
            g: 12,
            b: 11,
            a: 255,
        };
        let actual = fb.pixel(16, 16).expect("tile pixel");
        assert_eq!(actual, expected);
        // Darkened tile must be darker than or equal to the base colour.
        assert!(actual.r <= floor_base.r && actual.g <= floor_base.g && actual.b <= floor_base.b);
    }
    #[test]
    fn floor_sprite_fills_tile_rect_at_zoom_8() {
        let mut renderer = TilemapRenderer::new();
        renderer.tile_sprites[TileVisual::Floor.index()] = Some(red_sprite());
        let snapshot = floor_snapshot();
        let mut camera = Camera::new(32, 32);
        camera.set_position(0.0, 0.0);
        camera.set_zoom(8.0);
        let mut fb = FrameBuffer::new(32, 32).unwrap();
        renderer.draw(&snapshot, &camera, &mut fb).unwrap();
        let red = Color {
            r: 255,
            g: 0,
            b: 0,
            a: 255,
        };
        assert_eq!(fb.pixel(20, 20), Some(red));
        assert_eq!(fb.pixel(17, 17), Some(red));
        assert_eq!(fb.pixel(22, 17), Some(red));
        assert_eq!(fb.pixel(17, 22), Some(red));
        assert_eq!(fb.pixel(22, 22), Some(red));
        assert_ne!(fb.pixel(15, 15), Some(red));
    }

    #[test]
    fn door_sprite_changes_with_state() {
        let mut renderer = TilemapRenderer::new();
        renderer.tile_sprites[TileVisual::DoorClosed.index()] = Some(red_sprite());
        renderer.tile_sprites[TileVisual::DoorOpen.index()] = Some(blue_sprite());
        let camera = camera_zoom_16();
        let mut fb = FrameBuffer::new(32, 32).unwrap();
        renderer
            .draw(&door_snapshot(false), &camera, &mut fb)
            .unwrap();
        assert_eq!(
            fb.pixel(24, 24),
            Some(Color {
                r: 255,
                g: 0,
                b: 0,
                a: 255
            })
        );
        renderer
            .draw(&door_snapshot(true), &camera, &mut fb)
            .unwrap();
        assert_eq!(
            fb.pixel(24, 24),
            Some(Color {
                r: 0,
                g: 0,
                b: 255,
                a: 255
            })
        );
    }

    #[test]
    fn wall_falls_back_to_style_when_no_tile_sprite() {
        let renderer = TilemapRenderer::new();
        // No tile sprites loaded: every visual falls back to its color style.
        let snapshot = RenderSnapshot {
            tiles: vec![TileKind::Wall],
            width: 1,
            height: 1,
            player_position: None,
            player_facing: None,
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![],
            ui: Vec::new(),
            tile_states: vec![None],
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
        let camera = camera_zoom_16();
        let mut fb = FrameBuffer::new(32, 32).unwrap();
        renderer.draw(&snapshot, &camera, &mut fb).unwrap();
        let wall = Color {
            r: 40,
            g: 40,
            b: 60,
            a: 255,
        };
        assert_eq!(fb.pixel(24, 24), Some(wall));
    }

    fn four_tile_floor_snapshot() -> RenderSnapshot {
        RenderSnapshot {
            tiles: vec![TileKind::Floor; 4],
            width: 4,
            height: 1,
            player_position: None,
            player_facing: None,
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![],
            ui: Vec::new(),
            tile_states: vec![None, None, None, None],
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
        }
    }

    fn camera_at(zoom: f32) -> Camera {
        let mut camera = Camera::new(200, 200);
        camera.set_position(2.0, 0.0);
        camera.set_zoom(zoom);
        camera
    }

    /// Combined screen rect of the 4 floor tiles, computed from the same
    /// rounded-edge logic used by `draw`, so the test checks exactly the
    /// region the renderer is supposed to fill.
    fn four_tile_screen_rect(camera: &Camera) -> (i32, i32, i32, i32) {
        let mut left = i32::MAX;
        let mut right = i32::MIN;
        let mut top = i32::MAX;
        let mut bottom = i32::MIN;
        for tx in 0..4 {
            let (sl, st) = camera.world_to_screen(tx as f32, 0.0);
            let (sr, sb) = camera.world_to_screen((tx + 1) as f32, 1.0);
            left = left.min(sl.round() as i32);
            right = right.max(sr.round() as i32);
            top = top.min(st.round() as i32);
            bottom = bottom.max(sb.round() as i32);
        }
        (left, right, top, bottom)
    }

    /// Every pixel inside the 4 tiles' combined screen rect must be the sprite
    /// color, at fractional zooms where tile rects are not a whole number of
    /// pixels wide. This catches one-pixel gaps between tiles.
    #[test]
    fn tile_sprites_leave_no_gaps_at_fractional_zoom() {
        let mut renderer = TilemapRenderer::new();
        renderer.tile_sprites[TileVisual::Floor.index()] =
            Some(Sprite::new_test(16, 16, 255, 0, 0, 255));
        let snapshot = four_tile_floor_snapshot();
        let red = Color {
            r: 255,
            g: 0,
            b: 0,
            a: 255,
        };

        for zoom in [16.3, 13.7] {
            let camera = camera_at(zoom);
            let mut fb = FrameBuffer::new(200, 200).unwrap();
            renderer.draw(&snapshot, &camera, &mut fb).unwrap();

            let (left, right, top, bottom) = four_tile_screen_rect(&camera);

            // Every pixel inside the combined rect is red — no gaps.
            for y in top..bottom {
                for x in left..right {
                    assert_eq!(
                        fb.pixel(x as u32, y as u32),
                        Some(red),
                        "pixel ({x},{y}) at zoom {zoom} should be red, no gaps"
                    );
                }
            }
            // Just outside the left edge of the combined rect is the
            // transparent-black background, confirming the rect bounds.
            if left > 0 {
                let mid_y = top + (bottom - top) / 2;
                assert_eq!(
                    fb.pixel((left - 1) as u32, mid_y as u32),
                    Some(Color {
                        r: 0,
                        g: 0,
                        b: 0,
                        a: 0
                    }),
                    "pixel just left of the map at zoom {zoom} should be background"
                );
            }
        }
    }

    #[test]
    fn tile_sprite_partly_offscreen_samples_correct_columns() {
        // Sprite: left half red (cols 0-7), right half blue (cols 8-15).
        let sprite = Sprite::new_test_fn(16, 16, |col, _row| {
            if col < 8 {
                [255, 0, 0, 255] // red
            } else {
                [0, 0, 255, 255] // blue
            }
        });

        let mut renderer = TilemapRenderer::new();
        renderer.tile_sprites[TileVisual::Floor.index()] = Some(sprite);
        let snapshot = four_tile_floor_snapshot();

        // Camera so the tile's left 8 screen pixels are cut off by the FB's
        // left edge: screen_left of tile (0,0) = -8 at zoom 16.
        // screen_left = (0 - cam_x) * 16 + 16 = -8  =>  cam_x = 1.5
        let mut camera = Camera::new(32, 32);
        camera.set_position(1.5, 0.0);
        camera.set_zoom(16.0);

        let mut fb = FrameBuffer::new(32, 32).unwrap();
        renderer.draw(&snapshot, &camera, &mut fb).unwrap();

        // The tile's screen rect is [-8, 8) x [16, 32); clipped to the FB it
        // covers columns 0..7. Column 0 is the first on-screen pixel, which
        // samples sprite column 8 (the first blue column), not column 0 (red).
        let blue = Color {
            r: 0,
            g: 0,
            b: 255,
            a: 255,
        };
        for y in 16..32 {
            assert_eq!(fb.pixel(0, y), Some(blue), "row {y} column 0 must be blue");
            assert_eq!(fb.pixel(7, y), Some(blue), "row {y} column 7 must be blue");
        }
    }

    /// A single-tile snapshot whose only tile is a `Machine` at (0, 0).
    fn machine_snapshot(unpowered: bool) -> RenderSnapshot {
        RenderSnapshot {
            tiles: vec![TileKind::Machine],
            width: 1,
            height: 1,
            player_position: None,
            player_facing: None,
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![],
            ui: Vec::new(),
            tile_states: vec![None],
            inventory: vec![],
            ground_items: vec![],
            crew: vec![],
            power: if unpowered {
                PowerView {
                    unpowered_machines: vec![(0, 0)],
                    networks: vec![],
                }
            } else {
                PowerView::default()
            },
            atmos: AtmosView::default(),
            atmos_overlay: AtmosOverlayMode::default(),
            light: vec![],
            lighting_enabled: true,
            grids: Default::default(),
            sites: vec![],
            site_menu: vec![],
            faced_site: None,
            player_action: None,
        }
    }

    #[test]
    fn unpowered_machine_draws_machine_off_sprite_when_loaded() {
        // machine.png = (100, 150, 200), machine_off.png = blue.
        let mut renderer = TilemapRenderer::new();
        renderer.tile_sprites[TileVisual::Machine.index()] =
            Some(Sprite::new_test(16, 16, 100, 150, 200, 255));
        renderer.tile_sprites[TileVisual::MachineOff.index()] =
            Some(Sprite::new_test(16, 16, 0, 0, 255, 255));
        let snapshot = machine_snapshot(true);
        let camera = camera_zoom_16();
        let mut fb = FrameBuffer::new(32, 32).unwrap();
        renderer.draw(&snapshot, &camera, &mut fb).unwrap();
        let blue = Color {
            r: 0,
            g: 0,
            b: 255,
            a: 255,
        };
        assert_eq!(fb.pixel(24, 24), Some(blue));
    }

    #[test]
    fn unpowered_machine_darkened_without_machine_off_sprite() {
        let mut renderer = TilemapRenderer::new();
        renderer.tile_sprites[TileVisual::Machine.index()] =
            Some(Sprite::new_test(16, 16, 100, 150, 200, 255));
        // No machine_off.png sprite is loaded.
        let snapshot = machine_snapshot(true);
        let camera = camera_zoom_16();
        let mut fb = FrameBuffer::new(32, 32).unwrap();
        renderer.draw(&snapshot, &camera, &mut fb).unwrap();
        let machine_color = Color {
            r: 100,
            g: 150,
            b: 200,
            a: 255,
        };
        let darkened = fb.pixel(24, 24).expect("center pixel of unpowered machine");
        assert!(darkened.r < machine_color.r);
        assert!(darkened.g < machine_color.g);
        assert!(darkened.b < machine_color.b);
        assert_ne!(
            darkened,
            Color {
                r: 0,
                g: 0,
                b: 0,
                a: 0
            }
        );

        // A powered machine shows the machine.png color.
        let snapshot = machine_snapshot(false);
        let mut fb = FrameBuffer::new(32, 32).unwrap();
        renderer.draw(&snapshot, &camera, &mut fb).unwrap();
        assert_eq!(fb.pixel(24, 24), Some(machine_color));
    }

    #[test]
    fn load_tile_sprites_no_machine_off_no_warnings() {
        let dir = tempdir().unwrap();
        for name in [
            "wall.png",
            "floor.png",
            "door_closed.png",
            "door_open.png",
            "airlock_sealed.png",
            "airlock_open.png",
            "machine.png",
            "storage.png",
            "cable.png",
        ] {
            let path = dir.path().join(name);
            let pixels: Vec<u8> = std::iter::repeat([10u8, 20, 30, 255])
                .flatten()
                .take(16 * 16 * 4)
                .collect();
            save_buffer(path, &pixels, 16, 16, image::ColorType::Rgba8).unwrap();
        }
        // No machine_off.png is written: it is optional, so no warning.
        let mut renderer = TilemapRenderer::new();
        let warnings = renderer.load_tile_sprites(dir.path());
        assert!(
            warnings.is_empty(),
            "missing optional machine_off.png must not warn: {warnings:?}"
        );
    }

    /// With no sprites loaded, Space/Ground/Subfloor tiles draw their fallback
    /// colors (#0B0D14, #6B5236, #3A3D44).
    #[test]
    fn space_ground_subfloor_draw_fallback_colors() {
        fn draw_tile(kind: TileKind) -> Color {
            let renderer = TilemapRenderer::new();
            let snapshot = RenderSnapshot {
                tiles: vec![kind],
                width: 1,
                height: 1,
                player_position: None,
                player_facing: None,
                tick_count: 0,
                debug_text: String::new(),
                entities: vec![],
                ui: Vec::new(),
                tile_states: vec![None],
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
            let camera = camera_zoom_16();
            let mut fb = FrameBuffer::new(32, 32).unwrap();
            renderer.draw(&snapshot, &camera, &mut fb).unwrap();
            fb.pixel(24, 24).expect("center pixel of single tile")
        }

        let space = draw_tile(TileKind::Space);
        assert_eq!(
            space,
            Color {
                r: 0x0B,
                g: 0x0D,
                b: 0x14,
                a: 255
            },
            "Space fallback color"
        );
        let ground = draw_tile(TileKind::Ground);
        assert_eq!(
            ground,
            Color {
                r: 0x6B,
                g: 0x52,
                b: 0x36,
                a: 255
            },
            "Ground fallback color"
        );
        let subfloor = draw_tile(TileKind::Subfloor);
        assert_eq!(
            subfloor,
            Color {
                r: 0x3A,
                g: 0x3D,
                b: 0x44,
                a: 255
            },
            "Subfloor fallback color"
        );
    }

    /// With a loaded test sprite for Space, the sprite is drawn instead of the
    /// fallback color.
    #[test]
    fn space_tile_draws_loaded_sprite() {
        let mut renderer = TilemapRenderer::new();
        renderer.tile_sprites[TileVisual::Space.index()] =
            Some(Sprite::new_test(16, 16, 255, 0, 0, 255));
        let snapshot = RenderSnapshot {
            tiles: vec![TileKind::Space],
            width: 1,
            height: 1,
            player_position: None,
            player_facing: None,
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![],
            ui: Vec::new(),
            tile_states: vec![None],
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
        let camera = camera_zoom_16();
        let mut fb = FrameBuffer::new(32, 32).unwrap();
        renderer.draw(&snapshot, &camera, &mut fb).unwrap();
        let red = Color {
            r: 255,
            g: 0,
            b: 0,
            a: 255,
        };
        assert_eq!(fb.pixel(24, 24), Some(red));
    }

    /// Replicates `render_demo_png`'s camera and reads pixel values from a
    /// Space tile outside the hull and a floor tile inside it.
    #[test]
    fn demo_render_space_and_floor_pixels() {
        use crate::game::demo_scene::{STATION_MAX_X, STATION_MAX_Y, STATION_MIN_X, STATION_MIN_Y};

        let mut engine = GameEngine::new_demo_scene();
        let mut snapshot = crate::render::snapshot::build_snapshot(&mut engine);
        // This test checks the base fallback colours, so disable lighting
        // (every tile draws at level 15 / full brightness).
        snapshot.lighting_enabled = false;

        let tiles_w = (STATION_MAX_X - STATION_MIN_X + 1) as u32; // 53
        let tiles_h = (STATION_MAX_Y - STATION_MIN_Y + 1) as u32; // 37
        let zoom = Camera::fit_zoom(960, 720, tiles_w, tiles_h, 0.9);
        let mut cam = Camera::new(960, 720);
        let center_x = (STATION_MIN_X + STATION_MAX_X) as f32 / 2.0 + 0.5; // 90.5
        let center_y = (STATION_MIN_Y + STATION_MAX_Y) as f32 / 2.0 + 0.5; // 90.5
        cam.set_zoom(zoom);
        cam.set_position(center_x, center_y);

        let mut renderer = TilemapRenderer::new();
        // Load real assets so floor tiles draw floor.png; space tiles have no
        // sprite and draw their fallback color #0B0D14.
        let assets_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let _ = renderer.load_tile_sprites(&assets_root.join("sprites/tiles"));
        // This test checks the Space fallback colour, so it must not depend on
        // whether `space.png` is in the assets: drop any loaded Space sprite.
        renderer.tile_sprites[TileVisual::Space.index()] = None;

        let mut fb = FrameBuffer::new(960, 720).unwrap();
        renderer.draw(&snapshot, &cam, &mut fb).unwrap();

        // Space tile (117, 90) is outside the hull; its centre should be the
        // Space fallback color #0B0D14.
        let (sx, sy) = tile_screen_center(&cam, 117, 90);
        let space_px = fb.pixel(sx, sy).expect("space tile pixel");
        println!("Space tile (117,90) pixel at ({sx},{sy}): {:?}", space_px);
        assert_eq!(
            space_px,
            Color {
                r: 0x0B,
                g: 0x0D,
                b: 0x14,
                a: 255
            },
            "space tile should draw its fallback color"
        );

        // Floor tile (100, 80) is inside the hull.
        let (fx, fy) = tile_screen_center(&cam, 100, 80);
        let floor_px = fb.pixel(fx, fy).expect("floor tile pixel");
        println!("Floor tile (100,80) pixel at ({fx},{fy}): {:?}", floor_px);
    }

    /// Centre screen pixel of a tile under `cam`, matching the renderer's
    /// rounded-edge fill rect.
    fn tile_screen_center(cam: &Camera, tx: u32, ty: u32) -> (u32, u32) {
        let (sl, st) = cam.world_to_screen(tx as f32, ty as f32);
        let (sr, sb) = cam.world_to_screen((tx + 1) as f32, (ty + 1) as f32);
        (
            ((sl.round() as i32 + sr.round() as i32) / 2) as u32,
            ((st.round() as i32 + sb.round() as i32) / 2) as u32,
        )
    }

    fn cable_snapshot(tiles: &[TileKind], width: u32, height: u32) -> RenderSnapshot {
        RenderSnapshot {
            tiles: tiles.to_vec(),
            width,
            height,
            player_position: None,
            player_facing: None,
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![],
            ui: Vec::new(),
            tile_states: vec![None; (width * height) as usize],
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
        }
    }

    const CABLE_BASE_NAMES: [&str; 9] = [
        "wall.png",
        "floor.png",
        "door_closed.png",
        "door_open.png",
        "airlock_sealed.png",
        "airlock_open.png",
        "machine.png",
        "storage.png",
        "cable.png",
    ];

    fn write_test_sprite(dir: &std::path::Path, name: &str) {
        let path = dir.join(name);
        let pixels: Vec<u8> = std::iter::repeat([10u8, 20, 30, 255])
            .flatten()
            .take(16 * 16 * 4)
            .collect();
        save_buffer(path, &pixels, 16, 16, image::ColorType::Rgba8).unwrap();
    }

    #[test]
    fn cable_mask_isolated_cable_is_zero() {
        let snap = cable_snapshot(&[TileKind::Cable], 1, 1);
        assert_eq!(cable_mask(&snap, 0, 0), 0);
    }

    #[test]
    fn cable_mask_horizontal_middle_is_ew() {
        let tiles = [
            TileKind::Floor,
            TileKind::Cable,
            TileKind::Cable,
            TileKind::Cable,
            TileKind::Floor,
        ];
        let snap = cable_snapshot(&tiles, 5, 1);
        assert_eq!(cable_mask(&snap, 2, 0), 10);
    }

    #[test]
    fn cable_mask_vertical_middle_is_ns() {
        let tiles = [
            TileKind::Floor,
            TileKind::Cable,
            TileKind::Cable,
            TileKind::Cable,
            TileKind::Floor,
        ];
        let snap = cable_snapshot(&tiles, 1, 5);
        assert_eq!(cable_mask(&snap, 0, 2), 5);
    }

    #[test]
    fn cable_mask_corner_e_s_is_6() {
        let tiles = [
            TileKind::Cable,
            TileKind::Cable,
            TileKind::Cable,
            TileKind::Floor,
        ];
        let snap = cable_snapshot(&tiles, 2, 2);
        assert_eq!(cable_mask(&snap, 0, 0), 6);
    }

    #[test]
    fn cable_mask_t_e_s_w_is_14() {
        let tiles = [
            TileKind::Floor,
            TileKind::Floor,
            TileKind::Floor,
            TileKind::Cable,
            TileKind::Cable,
            TileKind::Cable,
            TileKind::Floor,
            TileKind::Cable,
            TileKind::Floor,
        ];
        let snap = cable_snapshot(&tiles, 3, 3);
        assert_eq!(cable_mask(&snap, 1, 1), 14);
    }

    #[test]
    fn cable_mask_cross_is_15() {
        let tiles = [
            TileKind::Floor,
            TileKind::Cable,
            TileKind::Floor,
            TileKind::Cable,
            TileKind::Cable,
            TileKind::Cable,
            TileKind::Floor,
            TileKind::Cable,
            TileKind::Floor,
        ];
        let snap = cable_snapshot(&tiles, 3, 3);
        assert_eq!(cable_mask(&snap, 1, 1), 15);
    }

    #[test]
    fn cable_mask_machine_n_and_cable_e_is_3() {
        let tiles = [
            TileKind::Floor,
            TileKind::Machine,
            TileKind::Floor,
            TileKind::Floor,
            TileKind::Cable,
            TileKind::Cable,
            TileKind::Floor,
            TileKind::Floor,
            TileKind::Floor,
        ];
        let snap = cable_snapshot(&tiles, 3, 3);
        assert_eq!(cable_mask(&snap, 1, 1), 3);
    }

    #[test]
    fn cable_mask_diagonal_cable_does_not_count() {
        let tiles = [
            TileKind::Cable,
            TileKind::Floor,
            TileKind::Floor,
            TileKind::Floor,
            TileKind::Cable,
            TileKind::Floor,
            TileKind::Floor,
            TileKind::Floor,
            TileKind::Cable,
        ];
        let snap = cable_snapshot(&tiles, 3, 3);
        assert_eq!(cable_mask(&snap, 1, 1), 0);
    }

    #[test]
    fn cable_mask_left_edge_w_bit_clear() {
        let tiles = [TileKind::Cable, TileKind::Cable];
        let snap = cable_snapshot(&tiles, 2, 1);
        assert_eq!(cable_mask(&snap, 0, 0), 2);
    }

    #[test]
    fn cable_mask_on_demo_snapshot() {
        let mut engine = GameEngine::new_demo_scene();
        let snap = build_snapshot(&mut engine);
        assert_eq!(cable_mask(&snap, 103, 80), 5);
        assert_eq!(cable_mask(&snap, 103, 77), 15);
        assert_eq!(cable_mask(&snap, 95, 77), 3);
        assert_eq!(cable_mask(&snap, 111, 77), 9);
    }

    #[test]
    fn cable_variant_file_name_masks() {
        assert_eq!(cable_variant_file_name(0), "cable_none.png");
        assert_eq!(cable_variant_file_name(5), "cable_ns.png");
        assert_eq!(cable_variant_file_name(10), "cable_ew.png");
        assert_eq!(cable_variant_file_name(15), "cable_nesw.png");
        let names: Vec<String> = (0..16).map(cable_variant_file_name).collect();
        let uniq: std::collections::HashSet<_> = names.iter().collect();
        assert_eq!(uniq.len(), 16, "all 16 variant names must differ");
    }

    #[test]
    fn cable_draws_red_ns_variant_for_middle_of_vertical_cable() {
        // 3-tile vertical cable at zoom 16; red cable_ns (mask 5) loaded.
        let mut renderer = TilemapRenderer::new();
        renderer.cable_sprites[5] = Some(red_sprite());
        let tiles = [TileKind::Cable, TileKind::Cable, TileKind::Cable];
        let snap = cable_snapshot(&tiles, 1, 3);
        let mut camera = Camera::new(32, 64);
        camera.set_position(0.0, 1.0);
        camera.set_zoom(16.0);
        let mut fb = FrameBuffer::new(32, 64).unwrap();
        renderer.draw(&snap, &camera, &mut fb).unwrap();
        let red = Color {
            r: 255,
            g: 0,
            b: 0,
            a: 255,
        };
        // Tile (0,1) centre is at screen (24, 40) with this camera.
        assert_eq!(fb.pixel(24, 40), Some(red));
    }

    #[test]
    fn cable_draws_blue_cable_png_when_no_variants_loaded() {
        // No cable variants loaded, but cable.png is blue → middle tile blue.
        let mut renderer = TilemapRenderer::new();
        renderer.tile_sprites[TileVisual::Cable.index()] = Some(blue_sprite());
        let tiles = [TileKind::Cable, TileKind::Cable, TileKind::Cable];
        let snap = cable_snapshot(&tiles, 1, 3);
        let mut camera = Camera::new(32, 64);
        camera.set_position(0.0, 1.0);
        camera.set_zoom(16.0);
        let mut fb = FrameBuffer::new(32, 64).unwrap();
        renderer.draw(&snap, &camera, &mut fb).unwrap();
        let blue = Color {
            r: 0,
            g: 0,
            b: 255,
            a: 255,
        };
        assert_eq!(fb.pixel(24, 40), Some(blue));
    }

    #[test]
    fn load_tile_sprites_without_cable_folder_no_extra_warnings() {
        let dir = tempdir().unwrap();
        for name in CABLE_BASE_NAMES {
            write_test_sprite(dir.path(), name);
        }
        // No cable/ subfolder: no extra warnings.
        let mut renderer = TilemapRenderer::new();
        let warnings = renderer.load_tile_sprites(dir.path());
        assert!(
            warnings.is_empty(),
            "missing cable/ folder must not warn: {warnings:?}"
        );
    }

    #[test]
    fn load_tile_sprites_cable_folder_only_ew_fifteen_warnings() {
        let dir = tempdir().unwrap();
        for name in CABLE_BASE_NAMES {
            write_test_sprite(dir.path(), name);
        }
        let cable_dir = dir.path().join("cable");
        std::fs::create_dir_all(&cable_dir).unwrap();
        write_test_sprite(&cable_dir, "cable_ew.png");
        let mut renderer = TilemapRenderer::new();
        let warnings = renderer.load_tile_sprites(dir.path());
        assert_eq!(
            warnings.len(),
            15,
            "15 missing variant warnings: {warnings:?}"
        );
        assert!(
            renderer.cable_sprites[10].is_some(),
            "cable_sprites[10] (mask E+W = cable_ew.png) should be loaded"
        );
    }

    // --- Construction site overlay and progress bar tests ---

    const FLOOR_COLOR: Color = Color {
        r: 220,
        g: 215,
        b: 200,
        a: 255,
    };
    const OUTLINE_COLOR: Color = Color {
        r: 241,
        g: 196,
        b: 15,
        a: 255,
    }; // #F1C40F
    const GREEN_BAR: Color = Color {
        r: 46,
        g: 204,
        b: 113,
        a: 255,
    }; // #2ECC71
    const ORANGE_BAR: Color = Color {
        r: 230,
        g: 126,
        b: 34,
        a: 255,
    }; // #E67E22

    fn overlay_camera() -> Camera {
        // Position the camera so world (0, 0) maps to screen (0, 0): tile
        // (0, 0) then covers [0, 16) x [0, 16) at zoom 16.
        let mut camera = Camera::new(32, 32);
        camera.set_position(1.0, 1.0);
        camera.set_zoom(16.0);
        camera
    }

    fn fill_floor(fb: &mut FrameBuffer) {
        let _ = fb.fill_rect(0, 0, 32, 32, FLOOR_COLOR);
    }

    fn test_site(progress: u16, deconstruct: bool) -> SiteView {
        SiteView {
            x: 0,
            y: 0,
            label: "Wall".to_string(),
            progress,
            deconstruct,
        }
    }

    #[test]
    fn draw_site_overlays_build_bar_is_green() {
        // Zoom 16 -> a tile is 16 px. Progress 10/20 -> an 8-px-wide bar across
        // the bottom-left half of the tile.
        let mut fb = FrameBuffer::new(32, 32).unwrap();
        fill_floor(&mut fb);
        let cam = overlay_camera();
        draw_site_overlays(&[test_site(10, false)], &cam, &mut fb, None).unwrap();

        for y in 14..16 {
            for x in 0..8 {
                assert_eq!(fb.pixel(x, y), Some(GREEN_BAR), "green bar at ({x}, {y})");
            }
        }
        // Floor colour shows above the bar.
        assert_eq!(fb.pixel(4, 10), Some(FLOOR_COLOR));
        // With no site.png, a #F1C40F outline is drawn around the tile.
        assert_eq!(fb.pixel(0, 0), Some(OUTLINE_COLOR));
        assert_eq!(fb.pixel(15, 15), Some(OUTLINE_COLOR));
    }

    #[test]
    fn draw_site_overlays_deconstruct_bar_is_orange() {
        let mut fb = FrameBuffer::new(32, 32).unwrap();
        fill_floor(&mut fb);
        let cam = overlay_camera();
        draw_site_overlays(&[test_site(10, true)], &cam, &mut fb, None).unwrap();

        for y in 14..16 {
            for x in 0..8 {
                assert_eq!(fb.pixel(x, y), Some(ORANGE_BAR), "orange bar at ({x}, {y})");
            }
        }
    }

    #[test]
    fn draw_site_overlays_sprite_draws_opaque_pixels() {
        let mut fb = FrameBuffer::new(32, 32).unwrap();
        fill_floor(&mut fb);
        let cam = overlay_camera();
        let sprite = Sprite::new_test(16, 16, 255, 0, 0, 255); // opaque red
        draw_site_overlays(&[test_site(0, false)], &cam, &mut fb, Some(&sprite)).unwrap();

        // The opaque site.png sprite appears over the tile.
        assert_eq!(
            fb.pixel(8, 8),
            Some(Color {
                r: 255,
                g: 0,
                b: 0,
                a: 255
            })
        );
    }

    #[test]
    fn draw_site_overlays_outline_when_no_sprite() {
        let mut fb = FrameBuffer::new(32, 32).unwrap();
        fill_floor(&mut fb);
        let cam = overlay_camera();
        draw_site_overlays(&[test_site(0, false)], &cam, &mut fb, None).unwrap();

        assert_eq!(fb.pixel(0, 0), Some(OUTLINE_COLOR));
        assert_eq!(fb.pixel(15, 0), Some(OUTLINE_COLOR));
        assert_eq!(fb.pixel(0, 15), Some(OUTLINE_COLOR));
        assert_eq!(fb.pixel(15, 15), Some(OUTLINE_COLOR));
    }

    #[test]
    fn draw_site_overlays_alpha_blends_transparent_centre() {
        // site.png is mostly transparent: an alpha-blended overlay must leave
        // the floor visible at the sprite's transparent centre and draw only
        // the opaque border on top of the tile.
        let mut fb = FrameBuffer::new(32, 32).unwrap();
        fill_floor(&mut fb);
        let cam = overlay_camera();
        let sprite = Sprite::new_test_fn(16, 16, |col, row| {
            if col == 0 || col == 15 || row == 0 || row == 15 {
                [0, 0, 255, 255] // opaque blue border
            } else {
                [0, 0, 0, 0] // transparent centre
            }
        });
        draw_site_overlays(&[test_site(0, false)], &cam, &mut fb, Some(&sprite)).unwrap();

        // Centre pixel still shows the floor colour (alpha-0 blends through).
        assert_eq!(fb.pixel(8, 8), Some(FLOOR_COLOR));
        // Border pixel is the overlay's colour (alpha-255 overwrites).
        assert_eq!(
            fb.pixel(0, 8),
            Some(Color {
                r: 0,
                g: 0,
                b: 255,
                a: 255
            })
        );
    }
}
