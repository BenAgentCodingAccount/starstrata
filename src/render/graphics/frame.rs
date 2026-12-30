// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! What a graphics renderer draws with, and the CPU frame.
//!
//! [`RenderAssets`] holds every loaded asset a frame needs: tile sprites and
//! styles, entity sprites, the font and the construction-site overlay. Both
//! the CPU renderer ([`super::softbuffer_renderer::SoftbufferRenderer`]) and
//! the GPU renderer ([`super::gpu::WgpuRenderer`]) own one, so assets load
//! the same way for both.
//!
//! [`draw_frame_cpu`] draws a whole frame into a [`FrameBuffer`]. It is the
//! reference picture: the GPU renderer draws the same layers in the same
//! order.

use std::path::Path;

use crate::render::graphics::gpu::batch::{
    draw_screens, layers_back_to_front, other_stacks, push_above, push_background, push_coats,
    push_dabs, push_ghosts, push_ground, push_paint, push_shapes, push_sight, stack_views, Pose,
    TilesAt, Uprights,
};
use crate::render::graphics::native::ONE_TILE;
use crate::render::graphics::raster::draw_quads;
use crate::render::sprite_registry::{ShapedPictures, SpriteRegistry};

use crate::game::Defs;
use crate::render::graphics::camera::Camera;
use crate::render::graphics::font_renderer::FontRenderer;
use crate::render::graphics::framebuffer::{Color, FrameBuffer};
use crate::render::graphics::sprite_loader::{Sprite, SpriteLoader};
use crate::render::graphics::sprite_renderer::SpriteRenderer;
use crate::render::graphics::tilemap_renderer::{draw_site_overlays, TilemapRenderer};
use crate::render::graphics::ui_draw::draw_ui;
use crate::render::graphics_errors::GraphicsError;
use crate::render::snapshot::RenderSnapshot;
use crate::render::ui::Face;

/// The fonts of the faces besides the first, in the assets folder, and what is
/// in each. The last two are made by `art/font.py`.
pub const FACE_FONTS: [(Face, &str, &str); 3] = [
    (Face::Mono, "fonts/JetBrainsMono-Regular.ttf", "figures"),
    (
        Face::Machine,
        "fonts/StarstrataPlate-Bold.ttf",
        "machine readouts",
    ),
    (Face::Note, "fonts/StarstrataNote-Oblique.ttf", "remarks"),
];

/// Background colour behind the map: dark blue-grey `#1E1E23`.
pub const CLEAR_COLOR: Color = Color {
    r: 30,
    g: 30,
    b: 35,
    a: 255,
};

/// Debug text: drawn at x 10, one line every 18 px from y 10, size 16.
pub const DEBUG_TEXT_X: i32 = 10;
/// Top of the first debug text line.
pub const DEBUG_TEXT_Y: i32 = 10;
/// Distance between debug text lines.
pub const DEBUG_TEXT_LINE_STEP: i32 = 18;
/// Debug text size in pixels.
pub const DEBUG_TEXT_SIZE: f32 = 16.0;

/// Every loaded asset a frame is drawn with.
#[derive(Debug, Default)]
pub struct RenderAssets {
    /// Tile sprites, colour styles and the tile drawing rules.
    pub tilemap: TilemapRenderer,
    /// Entity sprites and their size and anchor.
    pub sprites: SpriteRenderer,
    /// Which of them shaped walls and windows are drawn with.
    pub shaped: ShapedPictures,
    /// Text renderer; `None` until a font loads (text is then skipped).
    pub font: Option<FontRenderer>,
    /// Optional `tiles/site.png` overlay drawn on construction site tiles.
    pub site_overlay: Option<Sprite>,
    /// Light each tile by its own level, as the CPU renderer always does,
    /// instead of the GPU's smooth light blended per pixel
    /// (`gpu::light_field`). Off by default.
    pub per_tile_light: bool,
    /// Draw no screen effects (the GPU's post pass: the reactor's
    /// distortion), as the CPU renderer never does. Off by default.
    pub no_effects: bool,
}

impl RenderAssets {
    /// Empty assets: colour styles only, no sprites, no font.
    pub fn new() -> Self {
        Self::default()
    }

    /// Loads a font from bytes and installs it as the text renderer.
    ///
    /// Replaces any previously installed font.
    pub fn load_font(&mut self, font_bytes: &[u8]) -> Result<(), GraphicsError> {
        self.font = Some(FontRenderer::new(font_bytes)?);
        Ok(())
    }

    /// Gives the text renderer the font of `face`: nothing without a first
    /// ([`Self::load_font`]).
    pub fn load_face(&mut self, face: Face, font_bytes: &[u8]) -> Result<(), GraphicsError> {
        self.font
            .as_mut()
            .map_or(Ok(()), |f| f.add_face(face, font_bytes))
    }

    /// Load the game's assets from `assets_root` (the repository's `assets/`
    /// folder): the fonts `fonts/default.ttf`, [`FACE_FONTS`], entity sprites from `sprites/`,
    /// tile sprites from `sprites/tiles/` and the site overlay. `defs` says
    /// which kinds are drawn per heading.
    ///
    /// Nothing here is fatal: each missing or broken asset adds a warning
    /// and drawing falls back (no text, colour styles, magenta entities).
    pub fn load_from(&mut self, assets_root: &Path, defs: &Defs) -> Vec<String> {
        let mut warnings = Vec::new();
        let font_path = assets_root.join("fonts/default.ttf");
        match crate::render::graphics::asset_loader::load_font(&font_path) {
            Ok(bytes) => {
                if let Err(e) = self.load_font(&bytes) {
                    warnings.push(format!("failed to load font {}: {e}", font_path.display()));
                }
            }
            Err(e) => warnings.push(format!("failed to read font {}: {e}", font_path.display())),
        }
        if self.font.is_none() {
            warnings.push(
                "no font loaded; text rendering will be unavailable. Provide a valid .ttf                  font at assets/fonts/default.ttf to enable text rendering."
                    .to_string(),
            );
        }
        for (face, path, what) in FACE_FONTS {
            let path = assets_root.join(path);
            let bytes = crate::render::graphics::asset_loader::load_font(&path);
            if !bytes.is_ok_and(|bytes| self.load_face(face, &bytes).is_ok()) {
                warnings.push(format!(
                    "failed to load font {}: {what} are in the first font",
                    path.display()
                ));
            }
        }
        let sprite_dir = assets_root.join("sprites");
        self.sprites = SpriteRenderer::new();
        warnings.extend(self.sprites.register_def_sprites(&sprite_dir, defs));
        self.shaped = SpriteRegistry::new(defs).shaped();
        warnings.extend(self.tilemap.load_tile_sprites(&sprite_dir, defs));
        self.load_site_overlay(&sprite_dir.join("tiles/site.png"));
        warnings
    }

    /// Loads the optional `tiles/site.png` overlay sprite.
    ///
    /// A missing file leaves `site_overlay` as `None` with no warning: sites
    /// then draw a `#F1C40F` outline instead.
    pub fn load_site_overlay(&mut self, path: &Path) {
        if let Ok(sprite) = SpriteLoader::load_native(path, ONE_TILE) {
            self.site_overlay = Some(sprite);
        }
    }
}

/// Draw one whole frame from `snapshot` into `fb` on the CPU.
///
/// Layers, back to front, as in the GPU renderer
/// ([`crate::render::graphics::gpu::batch::build_frame`]):
/// 1. the space background, fixed to the world;
/// 2. every grid's tiles but Space, sites and entities, other grids at
///    their pose;
/// 3. shots in the air;
/// 4. black over what the possessed person can't see;
/// 5. UI and debug text.
///
/// Each grid is drawn as its stack: the levels seen through its holes,
/// then its own level. All grids' layers are drawn together by depth,
/// deepest first, other grids before the snapshot grid at each depth
/// ([`layers_back_to_front`]). The snapshot grid (the one the
/// player is on) is drawn by the tile and sprite renderers while nothing
/// turns it (the usual case); the background, other grids, and the
/// player's grid when docked a quarter turn round go through the quad
/// rasterizer ([`crate::render::graphics::raster`]).
pub fn draw_frame_cpu(
    assets: &mut RenderAssets,
    snapshot: &RenderSnapshot,
    camera: &Camera,
    fb: &mut FrameBuffer,
) -> Result<(), GraphicsError> {
    let (w, h) = (fb.width(), fb.height());
    fb.fill_rect(0, 0, w, h, CLEAR_COLOR)?;

    let others = other_stacks(snapshot);
    let own = stack_views(snapshot, snapshot);
    let own_up = Uprights::own(&snapshot.grids);
    let layers = layers_back_to_front(&others, &own, own_up);
    // The tile and sprite renderers draw the player's grid only when
    // nothing turns it: aboard a grid docked a quarter turn round, or one
    // swinging to a new up, the view turns and its images stand along the
    // tree's up, so it goes through the quads like every other grid.
    let fast_own = !camera.is_turned() && own_up.is_unturned();
    let mut quads = Vec::new();
    push_background(assets, snapshot, camera, &mut quads);
    for l in &layers {
        if l.own && fast_own {
            draw_quads(assets, &quads, camera, fb);
            quads.clear();
            assets.tilemap.draw_solid(l.layer, camera, fb)?;
            let at = TilesAt {
                pose: Pose::IDENTITY,
                up: Pose::IDENTITY,
                light: None,
                glow: false,
            };
            push_paint(assets, l.layer, camera, at, &mut quads);
            push_shapes(assets, l.layer, camera, at, &mut quads);
            push_coats(assets, l, camera, &mut quads);
            draw_quads(assets, &quads, camera, fb);
            quads.clear();
            draw_screens(assets, l, camera, fb)?;
            push_dabs(&l.layer.marks, Pose::IDENTITY, &mut quads);
            let still = Pose::IDENTITY;
            push_ghosts(assets, l.layer, still, still, &mut quads);
            draw_quads(assets, &quads, camera, fb);
            quads.clear();
            draw_site_overlays(&l.layer.sites, camera, fb, assets.site_overlay.as_ref())?;
            assets.sprites.draw(l.layer, camera, fb)?;
        } else {
            push_ground(assets, l, camera, &mut quads);
            draw_quads(assets, &quads, camera, fb);
            quads.clear();
            draw_screens(assets, l, camera, fb)?;
            push_above(assets, l, camera, &mut quads);
        }
    }
    push_dabs(&snapshot.shots, Pose::IDENTITY, &mut quads);
    if let Some(field) = &snapshot.grids.sight {
        push_sight(field, camera, &mut quads);
    }
    draw_quads(assets, &quads, camera, fb);

    if let Some(font) = &mut assets.font {
        if !snapshot.ui.is_empty() {
            draw_ui(&snapshot.ui, camera, font, fb, Some(&assets.sprites))?;
        }
        draw_debug_text(&snapshot.debug_text, font, fb)?;
    }
    Ok(())
}

/// Draw the debug text lines (if any) in white at the top-left.
pub fn draw_debug_text<C: crate::render::graphics::canvas::Canvas + ?Sized>(
    debug_text: &str,
    font: &mut FontRenderer,
    canvas: &mut C,
) -> Result<(), GraphicsError> {
    let white = Color {
        r: 255,
        g: 255,
        b: 255,
        a: 255,
    };
    for (i, line) in debug_text.lines().enumerate() {
        let y = DEBUG_TEXT_Y + (i as i32) * DEBUG_TEXT_LINE_STEP;
        font.rasterize_text(line, DEBUG_TEXT_X, y, DEBUG_TEXT_SIZE, white, canvas)?;
    }
    Ok(())
}
