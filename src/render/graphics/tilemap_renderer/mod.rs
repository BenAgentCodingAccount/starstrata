// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Tilemap renderer: draws tiles from a [`RenderSnapshot`] into a
//! [`FrameBuffer`] using the [`Camera`] world-to-screen transform.
//!
//! Gated behind `#[cfg(feature = "graphics")]`.

mod cable;
#[cfg(feature = "graphics")]
mod draw;
#[cfg(feature = "graphics")]
mod look;
mod sites;
#[cfg(all(feature = "graphics", test))]
mod tests;
mod visual;

pub use cable::*;
#[cfg(feature = "graphics")]
pub use look::*;
pub use sites::*;
pub use visual::*;

use std::collections::HashSet;

#[cfg(feature = "graphics")]
use crate::game::heading::Heading;
#[cfg(feature = "graphics")]
use crate::game::world::{TileKind, TileState};
#[cfg(feature = "graphics")]
use crate::game::Defs;
#[cfg(feature = "graphics")]
use crate::render::atmos_colors::{
    band_color, blend_over_opaque, tile_overlay_band, OVERLAY_ALPHA,
};
#[cfg(feature = "graphics")]
use crate::render::graphics::camera::Camera;
#[cfg(feature = "graphics")]
use crate::render::graphics::framebuffer::{Color, FrameBuffer};
#[cfg(feature = "graphics")]
use crate::render::graphics::heading_images::{slot, HeadingImages};
#[cfg(feature = "graphics")]
use crate::render::graphics::sprite_loader::{
    draw_sprite_scaled_clipped, draw_sprite_to_rect, Sprite, SpriteLoader,
};
#[cfg(feature = "graphics")]
use crate::render::graphics_errors::GraphicsError;
#[cfg(feature = "graphics")]
use crate::render::lighting::{darken, effective_level, DarkenedCache, TintedCache, MAX_LEVEL};
#[cfg(feature = "graphics")]
use crate::render::snapshot::{LadderLook, RenderSnapshot, SiteView};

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
    /// Style for each tile kind, indexed by `TileKind as usize`.
    styles: [TileStyle; TileKind::ALL.len()],
    /// Style for open doors.
    door_open_style: TileStyle,
    /// Style for unsealed airlocks.
    airlock_unsealed_style: TileStyle,
    /// Optional images per [`TileVisual`], indexed by [`TileVisual::index`],
    /// one per heading for kinds drawn per heading. When a visual has
    /// images they are drawn instead of the color style.
    tile_sprites: [Option<HeadingImages>; TileVisual::ALL.len()],
    /// Optional per-variant cable sprite, indexed by connection mask (see
    /// [`cable_mask`]). Mask 0 is `cable_none.png`, mask 15 is `cable_nesw.png`,
    /// etc. When a variant is not loaded the renderer falls back to `cable.png`
    /// and then to the cable color style.
    cable_sprites: [Option<Sprite>; 16],
    /// Pre-darkened copies of each tile image, one per light level (0-15),
    /// built once when sprites load, keyed by [`tile_slot`].
    tile_cache: DarkenedCache,
    /// Pre-darkened copies of each cable variant sprite, one per light level.
    cable_cache: DarkenedCache,
    /// F5 overlay-tinted copies of each tile image, one per overlay mode and
    /// band, built once when sprites load, keyed by [`tile_slot`].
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
    /// - Open: Solid #1A1C24 (26, 28, 36, 255), a dark hole until the level
    ///   below is drawn through it
    /// - Stairs: Solid #8A8F98 (138, 143, 152, 255)
    /// - Ladder: Solid #6E7480 (110, 116, 128, 255)
    /// - Cable riser: Solid #C9A227 (201, 162, 39, 255)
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
                TileStyle::Solid(Color {
                    r: 26,
                    g: 28,
                    b: 36,
                    a: 255,
                }), // Open #1A1C24
                TileStyle::Solid(Color {
                    r: 138,
                    g: 143,
                    b: 152,
                    a: 255,
                }), // Stairs #8A8F98
                TileStyle::Solid(Color {
                    r: 110,
                    g: 116,
                    b: 128,
                    a: 255,
                }), // Ladder #6E7480
                TileStyle::Solid(Color {
                    r: 201,
                    g: 162,
                    b: 39,
                    a: 255,
                }), // Cable riser #C9A227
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

    /// Loads the images of every [`TileVisual`] from `tiles_dir`, keyed by
    /// [`TileVisual::file_name`]. A kind drawn per heading (its definition
    /// in `defs`) also loads its `_n`, `_e` and maybe `_w` images (see
    /// [`HeadingImages::load`]).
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
    pub fn load_tile_sprites(&mut self, tiles_dir: &std::path::Path, defs: &Defs) -> Vec<String> {
        let mut warnings = Vec::new();
        for visual in TileVisual::ALL {
            let path = tiles_dir.join(visual.file_name());
            let heading = defs.tile(visual.kind()).heading;
            match HeadingImages::load(&path, heading) {
                Ok(images) => {
                    self.tile_sprites[visual.index()] = Some(images);
                }
                Err(_) => {
                    // `machine_off.png` is optional, and the three under-floor
                    // tile sprites (`ground.png`, `space.png`, `subfloor.png`)
                    // are optional too: the art is drawn separately and a
                    // missing file falls back to the color style with no
                    // warning. `lamp.png` is optional as well (the darkened
                    // lamp art is a later item), and so is `helm.png`.
                    // `open.png` too: an Open tile shows the level below
                    // and its ledge overlays, not a picture of its own.
                    // The stairs, ladder and riser art (z-levels) is
                    // optional like the helm's: without it they draw their
                    // colour.
                    if !matches!(
                        visual,
                        TileVisual::MachineOff
                            | TileVisual::Ground
                            | TileVisual::Space
                            | TileVisual::Subfloor
                            | TileVisual::Lamp
                            | TileVisual::Helm
                            | TileVisual::Open
                            | TileVisual::Stairs
                            | TileVisual::LadderUp
                            | TileVisual::LadderDown
                            | TileVisual::LadderBoth
                            | TileVisual::CableRiser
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
            self.cache_tile_images(visual);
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
}

#[cfg(feature = "graphics")]
impl Default for TilemapRenderer {
    fn default() -> Self {
        Self::new()
    }
}
