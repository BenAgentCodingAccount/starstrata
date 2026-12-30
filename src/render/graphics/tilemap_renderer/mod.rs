// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Tilemap renderer: draws tiles from a [`RenderSnapshot`] into a
//! [`FrameBuffer`] using the [`Camera`] world-to-screen transform.
//!
//! Gated behind `#[cfg(feature = "graphics")]`.

#[cfg(feature = "graphics")]
mod cut;
#[cfg(feature = "graphics")]
mod draw;
#[cfg(feature = "graphics")]
mod joined;
#[cfg(feature = "graphics")]
mod laid;
#[cfg(feature = "graphics")]
mod ledge;
#[cfg(feature = "graphics")]
mod light_blocks;
#[cfg(feature = "graphics")]
mod look;
#[cfg(feature = "graphics")]
mod masks;
#[cfg(feature = "graphics")]
mod shaped;
mod sites;
#[cfg(all(feature = "graphics", test))]
mod tests;
mod visual;

#[cfg(feature = "graphics")]
pub use joined::runs_upright;
#[cfg(feature = "graphics")]
pub use laid::*;
#[cfg(feature = "graphics")]
pub use ledge::*;
#[cfg(feature = "graphics")]
pub use look::*;
#[cfg(feature = "graphics")]
pub use masks::*;
pub use sites::*;
pub use visual::*;

use std::collections::HashSet;

#[cfg(feature = "graphics")]
use crate::game::defs::RoomPart;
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
use crate::render::graphics::native::ONE_TILE;
#[cfg(feature = "graphics")]
use crate::render::graphics::sprite_loader::{
    draw_sprite_scaled_clipped, draw_sprite_to_rect, Sprite,
};
#[cfg(feature = "graphics")]
use crate::render::graphics_errors::GraphicsError;
#[cfg(feature = "graphics")]
use crate::render::lighting::{
    darken, drawn_level, effective_level, DarkenedCache, TintedCache, MAX_LEVEL,
};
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
    /// Style for a room's roof seen from above, without `roof.png`.
    roof_style: TileStyle,
    /// Optional images per [`TileVisual`], indexed by [`TileVisual::index`],
    /// one per heading for kinds drawn per heading. When a visual has
    /// images they are drawn instead of the color style.
    tile_sprites: Vec<Option<HeadingImages>>,
    /// `tile_sprites` with the floor plate cut away, for what stands on
    /// one ([`cut`]).
    cut: Vec<Option<HeadingImages>>,
    /// Images of the visuals that join their neighbours, by side mask,
    /// indexed by [`TileVisual::index`]; drawn in place of `tile_sprites`
    /// by those that have them (see [`joined`]).
    joined: Vec<MaskSprites>,
    /// What each kind joins, from the defs (built-in until loaded).
    joins: joined::Joins,
    /// The art of each kind laid on the subfloor, indexed by
    /// `SubfloorKind as usize`: an image per side mask (see [`laid_mask`]).
    /// A variant not loaded is not drawn.
    laid: Vec<LaidArt>,
    /// Optional open-space ledge overlays, by side mask (see
    /// [`ledge_mask`]), masks 1-15 from `open_edge/`.
    ledges: MaskSprites,
    /// Darkened copies of each tile image, one per light level (0-15),
    /// keyed by [`tile_slot`].
    tile_cache: DarkenedCache,
    /// F5 overlay-tinted copies of each tile image, one per overlay mode and
    /// band, keyed by [`tile_slot`].
    tile_tint: TintedCache,
    /// Which kinds block light, from the defs (built-in until loaded).
    light_blocks: light_blocks::LightBlocks,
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
    /// - Window #6EAAC8, Table #786048, Bunk #5A6E96, Locker #606874,
    ///   Hydroponics #468C46, and the medbay's operating table #B4C8C8,
    ///   medical bed #DCE6F0, IV stand #A0B4C8, sleeper #50A0B4 and body
    ///   scanner #6496C8, and the recharger #78828C: Solid, until
    ///   their sprites load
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
                TileStyle::Solid(Color {
                    r: 110,
                    g: 170,
                    b: 200,
                    a: 255,
                }), // Window #6EAAC8
                TileStyle::Solid(Color {
                    r: 120,
                    g: 96,
                    b: 72,
                    a: 255,
                }), // Table #786048
                TileStyle::Solid(Color {
                    r: 90,
                    g: 110,
                    b: 150,
                    a: 255,
                }), // Bunk #5A6E96
                TileStyle::Solid(Color {
                    r: 96,
                    g: 104,
                    b: 116,
                    a: 255,
                }), // Locker #606874
                TileStyle::Solid(Color {
                    r: 70,
                    g: 140,
                    b: 70,
                    a: 255,
                }), // Hydroponics #468C46
                TileStyle::Solid(Color {
                    r: 180,
                    g: 200,
                    b: 200,
                    a: 255,
                }), // OperatingTable #B4C8C8
                TileStyle::Solid(Color {
                    r: 220,
                    g: 230,
                    b: 240,
                    a: 255,
                }), // MedicalBed #DCE6F0
                TileStyle::Solid(Color {
                    r: 160,
                    g: 180,
                    b: 200,
                    a: 255,
                }), // IvStand #A0B4C8
                TileStyle::Solid(Color {
                    r: 80,
                    g: 160,
                    b: 180,
                    a: 255,
                }), // Sleeper #50A0B4
                TileStyle::Solid(Color {
                    r: 100,
                    g: 150,
                    b: 200,
                    a: 255,
                }), // BodyScanner #6496C8
                TileStyle::Solid(Color {
                    r: 120,
                    g: 130,
                    b: 140,
                    a: 255,
                }), // Recharger #78828C
                TileStyle::Solid(Color {
                    r: 110,
                    g: 120,
                    b: 125,
                    a: 255,
                }), // Scrubber #6E787D
                TileStyle::Solid(Color {
                    r: 90,
                    g: 130,
                    b: 190,
                    a: 255,
                }), // OxygenGenerator #5A82BE
                TileStyle::Solid(Color {
                    r: 80,
                    g: 140,
                    b: 90,
                    a: 255,
                }), // Battery #508C5A
                TileStyle::Solid(Color {
                    r: 74,
                    g: 66,
                    b: 62,
                    a: 255,
                }), // Rock #4A423E
                TileStyle::Solid(Color {
                    r: 122,
                    g: 92,
                    b: 170,
                    a: 255,
                }), // OreVein #7A5CAA
                TileStyle::Solid(Color {
                    r: 196,
                    g: 140,
                    b: 48,
                    a: 255,
                }), // MiningModule #C48C30
                TileStyle::Solid(Color {
                    r: 150,
                    g: 60,
                    b: 60,
                    a: 255,
                }), // LaserTurret #963C3C
                TileStyle::Solid(Color {
                    r: 92,
                    g: 99,
                    b: 120,
                    a: 255,
                }), // Refinery #5C6378
                TileStyle::Solid(Color {
                    r: 78,
                    g: 104,
                    b: 128,
                    a: 255,
                }), // Fabricator #4E6880
                TileStyle::Solid(Color {
                    r: 70,
                    g: 130,
                    b: 220,
                    a: 255,
                }), // Telescope #4682DC
                TileStyle::Solid(Color {
                    r: 90,
                    g: 190,
                    b: 140,
                    a: 255,
                }), // PassiveRadar #5ABE8C
                TileStyle::Solid(Color {
                    r: 200,
                    g: 90,
                    b: 80,
                    a: 255,
                }), // ActiveRadar #C85A50
                TileStyle::Solid(Color {
                    r: 60,
                    g: 110,
                    b: 100,
                    a: 255,
                }), // SensorConsole #3C6E64
                TileStyle::Solid(Color {
                    r: 180,
                    g: 120,
                    b: 60,
                    a: 255,
                }), // GasPump #B4783C
                TileStyle::Solid(Color {
                    r: 170,
                    g: 60,
                    b: 50,
                    a: 255,
                }), // PipeValve #AA3C32
                TileStyle::Solid(Color {
                    r: 120,
                    g: 150,
                    b: 170,
                    a: 255,
                }), // GasTank #7896AA
                TileStyle::Solid(Color {
                    r: 70,
                    g: 130,
                    b: 210,
                    a: 255,
                }), // AirVent #4682D2
                TileStyle::Solid(Color {
                    r: 210,
                    g: 130,
                    b: 60,
                    a: 255,
                }), // AirIntake #D2823C
                TileStyle::Solid(Color {
                    r: 150,
                    g: 90,
                    b: 190,
                    a: 255,
                }), // GasFilter #965ABE
                TileStyle::Solid(Color {
                    r: 90,
                    g: 190,
                    b: 200,
                    a: 255,
                }), // AirSupply #5ABEC8
                TileStyle::Solid(Color {
                    r: 214,
                    g: 70,
                    b: 60,
                    a: 255,
                }), // SignalButton #D6463C
                TileStyle::Solid(Color {
                    r: 230,
                    g: 180,
                    b: 60,
                    a: 255,
                }), // SignalSwitch #E6B43C
                TileStyle::Solid(Color {
                    r: 90,
                    g: 200,
                    b: 170,
                    a: 255,
                }), // SignalSensor #5AC8AA
                TileStyle::Solid(Color {
                    r: 60,
                    g: 120,
                    b: 110,
                    a: 255,
                }), // LogicBox #3C786E
                TileStyle::Solid(Color {
                    r: 90,
                    g: 150,
                    b: 190,
                    a: 255,
                }), // WaterMelter #5A96BE
                TileStyle::Solid(Color {
                    r: 70,
                    g: 120,
                    b: 200,
                    a: 255,
                }), // WaterTank #4678C8
                TileStyle::Solid(Color {
                    r: 170,
                    g: 120,
                    b: 90,
                    a: 255,
                }), // Stove #AA785A
                TileStyle::Solid(Color {
                    r: 210,
                    g: 120,
                    b: 60,
                    a: 255,
                }), // Engine #D2783C
                TileStyle::Solid(Color {
                    r: 120,
                    g: 150,
                    b: 190,
                    a: 255,
                }), // ShipFrame #7896BE
                TileStyle::Solid(Color {
                    r: 60,
                    g: 120,
                    b: 80,
                    a: 255,
                }), // CardTable #3C7850
                TileStyle::Solid(Color {
                    r: 140,
                    g: 80,
                    b: 190,
                    a: 255,
                }), // Arcade #8C50BE
                TileStyle::Solid(Color {
                    r: 150,
                    g: 165,
                    b: 175,
                    a: 255,
                }), // MorgueDrawers #96A5AF
                TileStyle::Solid(Color {
                    r: 180,
                    g: 190,
                    b: 195,
                    a: 255,
                }), // MorgueSlab #B4BEC3
                TileStyle::Solid(Color {
                    r: 110,
                    g: 80,
                    b: 70,
                    a: 255,
                }), // Incinerator #6E5046
                TileStyle::Solid(Color {
                    r: 90,
                    g: 100,
                    b: 120,
                    a: 255,
                }), // EjectionChute #5A6478
                TileStyle::Solid(Color {
                    r: 150,
                    g: 110,
                    b: 60,
                    a: 255,
                }), // OreBin #966E3C
                TileStyle::Solid(Color {
                    r: 60,
                    g: 70,
                    b: 90,
                    a: 255,
                }), // BrokenWindow #3C465A
                TileStyle::Solid(Color {
                    r: 70,
                    g: 70,
                    b: 70,
                    a: 255,
                }), // BrokenMachine #464646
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
            roof_style: TileStyle::Solid(Color {
                r: 74,
                g: 80,
                b: 92,
                a: 255,
            }), // Roof #4A505C
            tile_sprites: vec![None; TileVisual::ALL.len()],
            cut: vec![None; TileVisual::ALL.len()],
            joined: no_joined(),
            joins: joined::Joins::of(Defs::builtin()),
            laid: crate::game::world::SubfloorKind::ALL
                .iter()
                .map(|_| LaidArt::default())
                .collect(),
            ledges: MaskSprites::new(),
            tile_cache: DarkenedCache::new(),
            tile_tint: TintedCache::new(),
            light_blocks: light_blocks::LightBlocks::of(Defs::builtin()),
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

    /// Loads the images of every [`TileVisual`] from `sprite_dir` (the
    /// `assets/sprites/` folder), each at its [`TileVisual::sprite_key`]
    /// (its tile kind's `sprite` in `defs` plus a state suffix). A kind
    /// drawn per heading (its definition in `defs`) loads `_s`, `_n`, `_e`
    /// and maybe `_w` images instead (see [`HeadingImages::load`]).
    ///
    /// A visual with a folder named after its picture also loads the images
    /// it is joined to its neighbours with ([`joined`]).
    ///
    /// A missing or unreadable file adds a warning (unless the visual is
    /// [`TileVisual::optional`]) and leaves that visual on its color style.
    /// A kind with no sprite key draws its color with no warning. Never
    /// panics.
    ///
    /// Also loads the art of each kind laid on the subfloor from the folder
    /// its `subfloor.ron` sprite names (`subfloor/cable/`), one image per
    /// side mask (see [`mask_file_name`]), with what it `joins`,
    /// and the open-space ledges from `tiles/open_edge/`.
    ///
    /// - If a folder does not exist: no warnings (the art may not be there
    ///   yet).
    /// - If it exists: one warning per missing variant file, so a misnamed
    ///   file gets noticed.
    pub fn load_tile_sprites(&mut self, sprite_dir: &std::path::Path, defs: &Defs) -> Vec<String> {
        let mut warnings = Vec::new();
        self.light_blocks = light_blocks::LightBlocks::of(defs);
        self.joins = joined::Joins::of(defs);
        self.tile_sprites = vec![None; TileVisual::ALL.len()];
        self.joined = no_joined();
        for visual in TileVisual::ALL {
            let Some(key) = visual.sprite_key(defs) else {
                continue;
            };
            let path = sprite_dir.join(format!("{key}.png"));
            let name = key.rsplit('/').next().unwrap_or(&key);
            warnings.extend(self.joined[visual.index()].load(
                &sprite_dir.join(&key),
                0..16,
                |mask| mask_file_name(name, mask),
            ));
            let heading = visual
                .kind()
                .map(|kind| defs.tile(kind).heading)
                .unwrap_or_default();
            match HeadingImages::load(&path, heading, ONE_TILE) {
                Ok(images) => self.tile_sprites[visual.index()] = Some(images),
                Err(_) if visual.optional() => {}
                Err(_) => {
                    warnings.push(format!("Failed to load tile sprite: {}", path.display()));
                }
            }
        }
        // Subfloor things' variants, one per side mask, and the open-space
        // ledges, one per side mask but 0. The folders are optional: when
        // one is absent there are no warnings.
        for kind in crate::game::world::SubfloorKind::ALL {
            let def = defs.subfloor(kind);
            let art = &mut self.laid[kind as usize];
            art.joins = def.joins.clone();
            if def.sprite.is_empty() {
                continue;
            }
            let name = def.sprite.rsplit('/').next().unwrap_or(&def.sprite);
            warnings.extend(art.sprites.load(&sprite_dir.join(&def.sprite), 0..16, |m| {
                mask_file_name(name, m)
            }));
        }
        warnings.extend(
            self.ledges
                .load(&sprite_dir.join(LEDGE_DIR), 1..16, ledge_file_name),
        );

        self.cut_tiles();

        // Drawing picks the copy for each tile's light level, with no
        // per-pixel work.
        for visual in TileVisual::ALL {
            self.cache_tile_images(visual);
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

/// No joined images, for each visual.
#[cfg(feature = "graphics")]
fn no_joined() -> Vec<MaskSprites> {
    TileVisual::ALL.map(|_| MaskSprites::new()).into()
}

#[cfg(feature = "graphics")]
impl Default for TilemapRenderer {
    fn default() -> Self {
        Self::new()
    }
}
