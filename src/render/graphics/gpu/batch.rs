// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Turn a [`RenderSnapshot`] into a list of textured quads.
//!
//! This is the GPU renderer's "what to draw" step. It needs no GPU, so it is
//! unit-tested on its own. Each [`Quad`] names an image ([`ImageKey`]) and a
//! rectangle, in world tiles ([`Space::World`]) or in screen pixels
//! ([`Space::Screen`]). World quads go through the camera transform in the
//! shader, which is where grid rotation will plug in later.
//!
//! The quads follow the CPU frame ([`crate::render::graphics::frame::draw_frame_cpu`])
//! layer by layer and use the same rules: tiles come from
//! [`TilemapRenderer::tile_look`], and UI and text come from the shared
//! [`Canvas`] layout code.

use std::collections::{HashMap, HashSet};

use crate::render::atmos_colors::{band_color, OVERLAY_ALPHA};
use crate::render::graphics::camera::Camera;
use crate::render::graphics::canvas::Canvas;
use crate::render::graphics::frame::{draw_debug_text, RenderAssets};
use crate::render::graphics::framebuffer::Color;
use crate::render::graphics::tilemap_renderer::{
    unpowered_machines, SpriteSlot, TileSource, TileStyle, MACHINE_OFF_DIM, SITE_BAR_TICKS,
    SITE_BUILD_BAR, SITE_DECONSTRUCT_BAR, SITE_OUTLINE,
};
use crate::render::graphics::ui_draw::draw_ui;
use crate::render::graphics_errors::GraphicsError;
use crate::render::lighting::{brightness, effective_level, MAX_LEVEL};
use crate::render::snapshot::{RenderSnapshot, SpriteId};

/// Which coordinate space a quad's rectangle is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Space {
    /// World tiles; the shader applies the camera.
    World,
    /// Screen pixels from the top-left of the window.
    Screen,
}

/// An image in the GPU atlas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageKey {
    /// A plain white block, for solid colour quads.
    White,
    /// A tile visual's sprite, by [`crate::render::graphics::tilemap_renderer::TileVisual::index`].
    Tile(u8),
    /// A cable variant sprite, by connection mask.
    Cable(u8),
    /// An entity sprite.
    Entity(SpriteId),
    /// The construction site overlay (`tiles/site.png`).
    SiteOverlay,
    /// A glyph coverage bitmap, by glyph key (character and size).
    Glyph(u64),
}

/// One textured quad.
///
/// The shader computes `rgb = image.rgb * mul.rgb`, then blends in the tint
/// (`mix(rgb, tint.rgb, tint.a)`), and draws with alpha `image.a * mul.a`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quad {
    /// Coordinate space of `rect`.
    pub space: Space,
    /// `[left, top, right, bottom]`.
    pub rect: [f32; 4],
    /// Image to draw.
    pub image: ImageKey,
    /// Mirror the image horizontally.
    pub flip_x: bool,
    /// Colour multiplier, RGBA.
    pub mul: [u8; 4],
    /// Tint colour RGB and tint strength (alpha).
    pub tint: [u8; 4],
}

impl Quad {
    /// A solid colour rectangle, blended with `color.a`.
    pub fn solid(space: Space, rect: [f32; 4], color: Color) -> Self {
        Quad {
            space,
            rect,
            image: ImageKey::White,
            flip_x: false,
            mul: [color.r, color.g, color.b, color.a],
            tint: [0; 4],
        }
    }

    /// An image drawn unchanged.
    pub fn image(space: Space, rect: [f32; 4], image: ImageKey) -> Self {
        Quad {
            space,
            rect,
            image,
            flip_x: false,
            mul: [255; 4],
            tint: [0; 4],
        }
    }
}

/// A glyph bitmap the atlas does not hold yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlyphBitmap {
    /// Width in pixels.
    pub w: u32,
    /// Height in pixels.
    pub h: u32,
    /// `w * h` coverage bytes, row-major.
    pub coverage: Vec<u8>,
}

/// Everything one frame draws.
#[derive(Debug, Default)]
pub struct FrameBatch {
    /// Quads, back to front.
    pub quads: Vec<Quad>,
    /// Glyphs the quads use that the atlas did not report as known.
    pub new_glyphs: HashMap<u64, GlyphBitmap>,
}

/// Grey multiplier for a light level (level 15 is white: unchanged).
fn light_mul(level: u8) -> [u8; 4] {
    let m = brightness(level);
    [m, m, m, 255]
}

/// Build the quads for one frame.
///
/// `known_glyph` says whether the atlas already holds a glyph; glyphs it
/// does not are returned in [`FrameBatch::new_glyphs`] for upload.
pub fn build_frame(
    assets: &mut RenderAssets,
    snapshot: &RenderSnapshot,
    camera: &Camera,
    known_glyph: &dyn Fn(u64) -> bool,
) -> Result<FrameBatch, GraphicsError> {
    let mut batch = FrameBatch::default();
    push_tiles(assets, snapshot, camera, &mut batch.quads);
    push_sites(assets, snapshot, camera, &mut batch.quads);
    push_entities(assets, snapshot, camera, &mut batch.quads);

    if let Some(font) = &mut assets.font {
        let (width, height) = camera.viewport();
        let mut canvas = QuadCanvas {
            batch: &mut batch,
            width,
            height,
            known_glyph,
        };
        if !snapshot.ui.is_empty() {
            draw_ui(&snapshot.ui, camera, font, &mut canvas)?;
        }
        draw_debug_text(&snapshot.debug_text, font, &mut canvas)?;
    }
    Ok(batch)
}

/// Tiles in view, plus the overlay on unpowered machines without art.
fn push_tiles(
    assets: &RenderAssets,
    snapshot: &RenderSnapshot,
    camera: &Camera,
    quads: &mut Vec<Quad>,
) {
    if snapshot.width == 0 || snapshot.height == 0 {
        return;
    }
    let (view_left, view_top, view_right, view_bottom) = camera.view_rect();
    let start_tx = (view_left.floor() as i32 - 1).max(0) as u32;
    let end_tx = (view_right.ceil().max(0.0) as u32).min(snapshot.width);
    let start_ty = (view_top.floor() as i32 - 1).max(0) as u32;
    let end_ty = (view_bottom.ceil().max(0.0) as u32).min(snapshot.height);

    let unpowered = unpowered_machines(snapshot);
    let mode = snapshot.atmos_overlay;
    let px = 1.0 / camera.zoom();
    // Plating lines need a tile at least 6 px across.
    let plating_lines = camera.zoom().round() >= 6.0;

    for ty in start_ty..end_ty {
        for tx in start_tx..end_tx {
            let look = assets.tilemap.tile_look(snapshot, tx, ty, &unpowered);
            let (x, y) = (tx as f32, ty as f32);
            let rect = [x, y, x + 1.0, y + 1.0];
            match look.source {
                TileSource::Sprite(slot) => {
                    let image = match slot {
                        SpriteSlot::Tile(visual) => ImageKey::Tile(visual.index() as u8),
                        SpriteSlot::Cable(mask) => ImageKey::Cable(mask),
                    };
                    let mut quad = Quad::image(Space::World, rect, image);
                    match look.band {
                        Some(band) => {
                            let (r, g, b) = band_color(mode, band);
                            quad.tint = [r, g, b, OVERLAY_ALPHA];
                        }
                        None => quad.mul = light_mul(look.level),
                    }
                    quads.push(quad);
                }
                TileSource::Style(style) => {
                    quads.push(Quad::solid(
                        Space::World,
                        rect,
                        look.shade(style.base(), mode),
                    ));
                    if let TileStyle::Plating { line, every, .. } = style {
                        if plating_lines {
                            let line = look.shade(line, mode);
                            if ty.is_multiple_of(every) {
                                quads.push(Quad::solid(
                                    Space::World,
                                    [x, y, x + 1.0, y + px],
                                    line,
                                ));
                            }
                            if tx.is_multiple_of(every) {
                                quads.push(Quad::solid(
                                    Space::World,
                                    [x, y, x + px, y + 1.0],
                                    line,
                                ));
                            }
                        }
                    }
                }
            }
            if look.dim {
                quads.push(Quad::solid(Space::World, rect, MACHINE_OFF_DIM));
            }
        }
    }
}

/// Construction sites: the site overlay (or an outline) and a progress bar.
fn push_sites(
    assets: &RenderAssets,
    snapshot: &RenderSnapshot,
    camera: &Camera,
    quads: &mut Vec<Quad>,
) {
    let px = 1.0 / camera.zoom();
    let tile_px = camera.zoom().round() as u32;
    let bar_h = if tile_px < 8 { 1.0 } else { 2.0 } * px;
    for site in &snapshot.sites {
        let (x, y) = (site.x as f32, site.y as f32);
        match &assets.site_overlay {
            Some(sprite) => {
                let h = sprite.height() as f32 / sprite.width() as f32;
                quads.push(Quad::image(
                    Space::World,
                    [x, y, x + 1.0, y + h],
                    ImageKey::SiteOverlay,
                ));
            }
            None => {
                for rect in [
                    [x, y, x + 1.0, y + px],
                    [x, y + 1.0 - px, x + 1.0, y + 1.0],
                    [x, y, x + px, y + 1.0],
                    [x + 1.0 - px, y, x + 1.0, y + 1.0],
                ] {
                    quads.push(Quad::solid(Space::World, rect, SITE_OUTLINE));
                }
            }
        }
        let bar_px = tile_px.saturating_mul(site.progress as u32) / SITE_BAR_TICKS;
        if bar_px > 0 {
            let color = if site.deconstruct {
                SITE_DECONSTRUCT_BAR
            } else {
                SITE_BUILD_BAR
            };
            let w = (bar_px as f32 * px).min(1.0);
            quads.push(Quad::solid(
                Space::World,
                [x, y + 1.0 - bar_h, x + w, y + 1.0],
                color,
            ));
        }
    }
}

/// Entities, sorted by layer then row (lower on screen in front).
/// Entities with no registered sprite draw a magenta tile.
fn push_entities(
    assets: &RenderAssets,
    snapshot: &RenderSnapshot,
    camera: &Camera,
    quads: &mut Vec<Quad>,
) {
    let mut drawn: Vec<_> = snapshot
        .entities
        .iter()
        .filter_map(|e| assets.sprites.sprite(e.sprite).map(|(s, d)| (e, s, d)))
        .collect();
    drawn.sort_by(|a, b| {
        a.0.layer
            .cmp(&b.0.layer)
            .then_with(|| a.0.position.1.cmp(&b.0.position.1))
    });

    let (view_left, view_top, view_right, view_bottom) = camera.view_rect();
    for (entity, sprite, def) in drawn {
        // Foot point: bottom-centre of the entity's tile.
        let foot_x = entity.position.0 as f32 + 0.5;
        let foot_y = entity.position.1 as f32 + 1.0;
        // Uniform scale that fits the sprite in its size in tiles.
        let (sw, sh) = (sprite.width() as f32, sprite.height() as f32);
        let scale = (def.size_tiles.0 / sw).min(def.size_tiles.1 / sh);
        let (w, h) = (sw * scale, sh * scale);
        let left = foot_x - w * def.anchor.0;
        let top = foot_y - h * def.anchor.1;
        let rect = [left, top, left + w, top + h];
        if rect[2] <= view_left || rect[0] >= view_right {
            continue;
        }
        if rect[3] <= view_top || rect[1] >= view_bottom {
            continue;
        }
        let idx = entity.position.1 as usize * snapshot.width as usize + entity.position.0 as usize;
        let level = effective_level(
            snapshot.lighting_enabled,
            snapshot.light.get(idx).copied().unwrap_or(MAX_LEVEL),
        );
        let mut quad = Quad::image(Space::World, rect, ImageKey::Entity(entity.sprite));
        quad.flip_x = entity.flip_x;
        quad.mul = light_mul(level);
        quads.push(quad);
    }

    let magenta = Color {
        r: 255,
        g: 0,
        b: 255,
        a: 255,
    };
    for entity in &snapshot.entities {
        if assets.sprites.sprite(entity.sprite).is_some() {
            continue;
        }
        let x = entity.position.0 as f32;
        let y = entity.position.1 as f32 + 0.5;
        quads.push(Quad::solid(Space::World, [x, y, x + 1.0, y + 1.0], magenta));
    }
}

/// [`Canvas`] that records screen-space quads instead of pixels.
struct QuadCanvas<'a> {
    batch: &'a mut FrameBatch,
    width: u32,
    height: u32,
    known_glyph: &'a dyn Fn(u64) -> bool,
}

impl Canvas for QuadCanvas<'_> {
    fn canvas_width(&self) -> u32 {
        self.width
    }

    fn canvas_height(&self) -> u32 {
        self.height
    }

    fn blend_rect(&mut self, x: i32, y: i32, w: u32, h: u32, color: Color) {
        if w == 0 || h == 0 {
            return;
        }
        let (x, y) = (x as f32, y as f32);
        self.batch.quads.push(Quad::solid(
            Space::Screen,
            [x, y, x + w as f32, y + h as f32],
            color,
        ));
    }

    fn draw_glyph(
        &mut self,
        key: u64,
        left: i32,
        top: i32,
        w: u32,
        h: u32,
        coverage: &[u8],
        color: Color,
    ) -> Result<(), GraphicsError> {
        if w == 0 || h == 0 {
            return Ok(());
        }
        if !(self.known_glyph)(key) && !self.batch.new_glyphs.contains_key(&key) {
            self.batch.new_glyphs.insert(
                key,
                GlyphBitmap {
                    w,
                    h,
                    coverage: coverage.to_vec(),
                },
            );
        }
        let (x, y) = (left as f32, top as f32);
        let mut quad = Quad::image(
            Space::Screen,
            [x, y, x + w as f32, y + h as f32],
            ImageKey::Glyph(key),
        );
        quad.mul = [color.r, color.g, color.b, color.a];
        self.batch.quads.push(quad);
        Ok(())
    }
}

/// Every image key a frame's quads use, for tests and atlas checks.
pub fn used_images(batch: &FrameBatch) -> HashSet<ImageKey> {
    batch.quads.iter().map(|q| q.image).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::GameEngine;
    use crate::render::atmos_colors::AtmosOverlayMode;
    use crate::render::graphics::sprite_loader::Sprite;
    use crate::render::graphics::tilemap_renderer::TileVisual;
    use crate::render::snapshot::build_snapshot;
    use crate::render::ui::UiElement;

    fn demo() -> RenderSnapshot {
        let mut engine = GameEngine::new_demo_scene();
        build_snapshot(&mut engine)
    }

    fn camera(zoom: f32, x: f32, y: f32) -> Camera {
        let mut camera = Camera::new(320, 240);
        camera.set_zoom(zoom);
        camera.set_position(x, y);
        camera
    }

    fn no_glyphs(_: u64) -> bool {
        false
    }

    #[test]
    fn every_visible_tile_gets_one_world_quad() {
        let mut assets = RenderAssets::new();
        let mut snapshot = demo();
        snapshot.entities.clear();
        // 320x240 at zoom 20 shows 16x12 tiles; culling keeps one extra
        // tile on the left and top edges.
        let batch = build_frame(
            &mut assets,
            &snapshot,
            &camera(20.0, 90.0, 90.0),
            &no_glyphs,
        )
        .unwrap();
        // Distinct whole-tile rectangles (plating lines are thin, and an
        // unpowered machine's dark overlay repeats its tile's rectangle).
        let tiles: HashSet<(i32, i32)> = batch
            .quads
            .iter()
            .filter(|q| q.space == Space::World)
            .filter(|q| q.rect[2] - q.rect[0] == 1.0 && q.rect[3] - q.rect[1] == 1.0)
            .map(|q| (q.rect[0] as i32, q.rect[1] as i32))
            .collect();
        assert_eq!(tiles.len(), 17 * 13);
        assert!(tiles.contains(&(81, 83)) && tiles.contains(&(97, 95)));
    }

    #[test]
    fn sprite_tile_is_darkened_by_its_light_level() {
        let mut assets = RenderAssets::new();
        assets.tilemap.set_tile_sprite(
            TileVisual::Floor,
            Sprite::new_test(4, 4, 200, 200, 200, 255),
        );
        let mut snapshot = demo();
        snapshot.entities.clear();
        let idx = 90 * snapshot.width as usize + 90;
        snapshot.light[idx] = 0;
        let batch = build_frame(
            &mut assets,
            &snapshot,
            &camera(20.0, 90.5, 90.5),
            &no_glyphs,
        )
        .unwrap();
        let quad = batch
            .quads
            .iter()
            .find(|q| q.rect[0] == 90.0 && q.rect[1] == 90.0)
            .expect("quad for tile (90, 90)");
        assert_eq!(quad.image, ImageKey::Tile(TileVisual::Floor.index() as u8));
        let m = brightness(0);
        assert_eq!(quad.mul, [m, m, m, 255]);
        assert_eq!(quad.tint[3], 0, "not tinted");
    }

    #[test]
    fn overlay_tints_sprite_tiles_unlit() {
        let mut assets = RenderAssets::new();
        assets.tilemap.set_tile_sprite(
            TileVisual::Floor,
            Sprite::new_test(4, 4, 200, 200, 200, 255),
        );
        let mut snapshot = demo();
        snapshot.atmos_overlay = AtmosOverlayMode::Pressure;
        let batch = build_frame(
            &mut assets,
            &snapshot,
            &camera(20.0, 90.5, 90.5),
            &no_glyphs,
        )
        .unwrap();
        let quad = batch
            .quads
            .iter()
            .find(|q| q.rect[0] == 90.0 && q.rect[1] == 90.0)
            .unwrap();
        assert_eq!(quad.mul, [255; 4], "tinted tiles are drawn unlit");
        assert_eq!(quad.tint[3], OVERLAY_ALPHA);
    }

    #[test]
    fn entities_draw_after_tiles_and_keep_their_flip() {
        let mut assets = RenderAssets::new();
        let mut snapshot = demo();
        let sprite = snapshot.entities[0].sprite;
        assets
            .sprites
            .register_sprite(sprite, Sprite::new_test(16, 16, 255, 255, 255, 255));
        snapshot.entities.truncate(1);
        snapshot.entities[0].flip_x = true;
        let (ex, ey) = snapshot.entities[0].position;
        let cam = camera(20.0, ex as f32 + 0.5, ey as f32 + 0.5);
        let batch = build_frame(&mut assets, &snapshot, &cam, &no_glyphs).unwrap();
        let last = batch.quads.last().unwrap();
        assert_eq!(last.image, ImageKey::Entity(sprite));
        assert!(last.flip_x);
        // A 1x1 sprite stands on its tile: it covers exactly that tile.
        assert_eq!(
            last.rect,
            [ex as f32, ey as f32, ex as f32 + 1.0, ey as f32 + 1.0]
        );
    }

    #[test]
    fn unregistered_entity_draws_a_magenta_tile() {
        let mut assets = RenderAssets::new();
        let mut snapshot = demo();
        snapshot.entities.truncate(1);
        let (ex, ey) = snapshot.entities[0].position;
        let cam = camera(20.0, ex as f32, ey as f32);
        let batch = build_frame(&mut assets, &snapshot, &cam, &no_glyphs).unwrap();
        let last = batch.quads.last().unwrap();
        assert_eq!(last.image, ImageKey::White);
        assert_eq!(last.mul, [255, 0, 255, 255]);
    }

    #[test]
    fn ui_text_becomes_screen_glyph_quads_and_new_glyphs_are_collected_once() {
        let font = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fonts/default.ttf"),
        )
        .unwrap();
        let mut assets = RenderAssets::new();
        assets.load_font(&font).unwrap();
        let mut snapshot = demo();
        snapshot.ui.push(UiElement::Text {
            x: 5,
            y: 5,
            size: 1600,
            color: (255, 255, 255, 255),
            text: "aaa".to_string(),
        });
        let cam = camera(20.0, 90.0, 90.0);
        let batch = build_frame(&mut assets, &snapshot, &cam, &no_glyphs).unwrap();
        let glyphs: Vec<_> = batch
            .quads
            .iter()
            .filter(|q| matches!(q.image, ImageKey::Glyph(_)))
            .collect();
        assert_eq!(glyphs.len(), 3);
        assert!(glyphs.iter().all(|q| q.space == Space::Screen));
        assert_eq!(batch.new_glyphs.len(), 1, "one bitmap for three 'a's");

        // Glyphs the atlas already holds are not sent again.
        let batch = build_frame(&mut assets, &snapshot, &cam, &|_| true).unwrap();
        assert!(batch.new_glyphs.is_empty());
    }
}
