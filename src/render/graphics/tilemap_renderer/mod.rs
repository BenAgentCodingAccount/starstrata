// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Tilemap renderer: draws tiles from a [`RenderSnapshot`] into a
//! [`FrameBuffer`] using the [`Camera`] world-to-screen transform.
//!
//! Gated behind `#[cfg(feature = "graphics")]`.

mod cable;
mod sites;
#[cfg(all(feature = "graphics", test))]
mod tests;
mod visual;

pub use cable::*;
pub use sites::*;
pub use visual::*;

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
            match SpriteLoader::load_kind_sprite(&path) {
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
