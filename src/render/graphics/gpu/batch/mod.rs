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
use std::sync::Arc;

use crate::game::heading::Heading;
use crate::render::graphics::camera::Camera;
use crate::render::graphics::canvas::Canvas;
use crate::render::graphics::frame::{draw_debug_text, RenderAssets};
use crate::render::graphics::framebuffer::Color;
use crate::render::graphics::gpu::light_field::{LightAtlas, LightRegion};
use crate::render::graphics::tilemap_renderer::SITE_OUTLINE;
use crate::render::graphics::tilemap_renderer::{background_level, TileVisual};
use crate::render::graphics::ui_draw::draw_ui;
use crate::render::graphics_errors::GraphicsError;
use crate::render::lighting::brightness;
use crate::render::snapshot::{Cell, RenderSnapshot, SpriteId};
use crate::render::ui::shape::Shape;
use crate::render::ui::Rect;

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
    /// The same, shining: a solid colour quad that glows as a mask does
    /// (a shot's bolt, a spark).
    Glow,
    /// One of the UI's shapes, worked out in the shader ([`Quad::shape`]).
    Shape,
    /// One cell of a sprite's image: a piece of its spot in the atlas.
    Cell(Cell),
    /// A tile visual's image for a heading, by
    /// [`crate::render::graphics::tilemap_renderer::TileVisual::index`].
    Tile(u8, Heading),
    /// A [`Self::Tile`] image with the floor plate cut away, to stand on
    /// painted floor.
    TileCut(u8, Heading),
    /// A tile visual's image joined to its neighbours, by its index and
    /// side mask.
    Joined(u8, u8),
    /// The image of a kind laid on the subfloor (`SubfloorKind as u8`),
    /// by side mask.
    Laid(u8, u8),
    /// An open-space ledge overlay, by side mask.
    Ledge(u8),
    /// An entity sprite's image for a heading (see
    /// [`crate::render::graphics::heading_images::HeadingImages`]).
    Entity(SpriteId, Heading),
    /// The construction site overlay (`tiles/site.png`).
    SiteOverlay,
    /// A glyph coverage bitmap, by glyph key (character and size).
    Glyph(u64),
    /// The glow mask of a [`Self::Tile`] image (see [`glow`]).
    TileGlow(u8, Heading),
    /// The glow mask of a [`Self::Joined`] image.
    JoinedGlow(u8, u8),
    /// The glow mask of an [`Self::Entity`] image (see [`glow`]).
    EntityGlow(SpriteId, Heading),
}

impl ImageKey {
    /// Whether this is a glow mask, drawn unlit and bloomed.
    pub fn is_glow(self) -> bool {
        matches!(
            self,
            ImageKey::TileGlow(..)
                | ImageKey::JoinedGlow(..)
                | ImageKey::EntityGlow(..)
                | ImageKey::Glow
        )
    }

    /// Whether this is open space's image, over which `quad.wgsl` draws
    /// the far stars, drifting slower than the world as the camera moves.
    pub fn is_space(self) -> bool {
        use crate::render::graphics::tilemap_renderer::TileVisual;
        matches!(self, ImageKey::Tile(v, _) if usize::from(v) == TileVisual::Space.index())
    }

    /// Whether this is the glow of a working screen (a machine's or a
    /// helm's), which `quad.wgsl` brings to life: it breathes and a faint
    /// scanline runs down it.
    pub fn is_screen(self) -> bool {
        use crate::render::graphics::tilemap_renderer::TileVisual;
        const SCREENS: [TileVisual; 2] = [TileVisual::Machine, TileVisual::Helm];
        matches!(self, ImageKey::TileGlow(v, _) if SCREENS.iter().any(|s| s.index() == usize::from(v)))
    }
}

/// One textured quad.
///
/// The shader computes `rgb = image.rgb * mul.rgb` (times the smooth light
/// at the pixel when `light` is set), then blends in the tint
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
    /// For world quads: where the quad's grid sits in the frame.
    pub pose: Pose,
    /// For a tile quad lit per pixel: where its layer's light is.
    pub light: Option<QuadLight>,
}

/// How a tile quad finds its light per pixel: its layer's region in the
/// frame's light atlas ([`LightRegion`]: the texel of tile (0, 0)), and the
/// quarter turns (clockwise) its rectangle is turned from its grid about
/// the middle of its tile, as [`Pose::upright_about`] turns it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuadLight {
    /// Texel column of the layer's tile x = 0.
    pub x: u16,
    /// Texel row of the layer's tile y = 0.
    pub y: u16,
    /// Quarter turns, 0 to 3.
    pub turns: u8,
}

impl QuadLight {
    /// The point of the quad's grid (in its tile coordinates) under point
    /// `(qx, qy)` of the quad's rectangle: turned back `turns` quarter
    /// turns about the middle of the tile it is in. `quad.wgsl` does the
    /// same.
    pub fn grid_point(&self, qx: f32, qy: f32) -> (f32, f32) {
        let (cx, cy) = (qx.floor() + 0.5, qy.floor() + 0.5);
        let (mut dx, mut dy) = (qx - cx, qy - cy);
        for _ in 0..self.turns {
            (dx, dy) = (dy, -dx);
        }
        (cx + dx, cy + dy)
    }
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
            pose: Pose::IDENTITY,
            light: None,
        }
    }

    /// One of the UI's shapes. It has no image, pose or light: their places
    /// hold its numbers (`instances.rs` packs them, `shape.wgsl` reads them).
    pub fn shape(shape: &Shape) -> Self {
        let (r, spill) = (shape.rect, shape.spill() as f32);
        let (numbers, word) = shape.packed();
        let bytes = |c: crate::render::ui::theme::Rgba| [c.0, c.1, c.2, c.3];
        Quad {
            space: Space::Screen,
            rect: [
                r.x as f32 - spill,
                r.y as f32 - spill,
                r.right() as f32 + spill,
                r.bottom() as f32 + spill,
            ],
            image: ImageKey::Shape,
            flip_x: false,
            mul: bytes(shape.color),
            tint: bytes(shape.second),
            pose: Pose {
                cos: numbers[0],
                sin: numbers[1],
                dx: numbers[2],
                dy: numbers[3],
            },
            light: Some(QuadLight {
                x: word as u16,
                y: (word >> 16) as u16,
                turns: 0,
            }),
        }
    }

    /// For a shape: the corners of what is drawn, in pixels from its box's
    /// top left corner.
    pub fn shape_corners(&self) -> [f32; 4] {
        let word = self.light.map_or(0, |light| light.x);
        let glow = f32::from(word >> 8);
        let raised = if word & 16 != 0 { 10.0 } else { 0.0 };
        let spill = glow.max(raised) + 1.0;
        let [l, t, r, b] = self.rect;
        [-spill, -spill, r - l - spill, b - t - spill]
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
            pose: Pose::IDENTITY,
            light: None,
        }
    }
}

impl From<Cell> for ImageKey {
    fn from(cell: Cell) -> Self {
        match cell.of {
            (1, 1) => ImageKey::Entity(cell.sprite, Heading::S),
            _ => ImageKey::Cell(cell),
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
    /// Every drawn layer's light, for quads lit per pixel (empty when
    /// smooth lighting is off).
    pub light: Arc<LightAtlas>,
    /// How many of `quads`, from the start, are as they were, where they
    /// were, in the last frame ([`BatchCache::reuse`]); all of the world.
    pub same_quads: usize,
    /// How many of `quads`, from the start, are the world (the rest are UI
    /// and text, drawn over any effects).
    pub world_quads: usize,
    /// What the post pass does to the world (empty: no post pass).
    pub effects: Effects,
}

/// Grey multiplier for a light level (level 15 is white: unchanged).
pub(super) fn light_mul(level: u8) -> [u8; 4] {
    let m = brightness(level);
    [m, m, m, 255]
}

/// A colour multiplier `mul` in light of colour `hue`.
pub(super) fn tinted(mul: [u8; 4], hue: [u8; 3]) -> [u8; 4] {
    let t = |m: u8, h: u8| (u16::from(m) * u16::from(h) / 255) as u8;
    [
        t(mul[0], hue[0]),
        t(mul[1], hue[1]),
        t(mul[2], hue[2]),
        mul[3],
    ]
}

/// Build the quads for one frame.
///
/// Layers, back to front:
/// 1. the space background, fixed to the world;
/// 2. each other grid's tiles, sites and entities, at its pose;
/// 3. the snapshot grid's tiles, sites and entities (no transform);
/// 4. shots in the air ([`RenderSnapshot::shots`]);
/// 5. black over what the possessed person can't see ([`push_sight`]);
/// 6. UI and debug text.
///
/// Each grid is drawn as its stack ([`stack_views`]): the levels seen
/// through its holes, then its own level. All grids' layers are drawn
/// together by depth, deepest first ([`layers_back_to_front`]).
///
/// No grid draws its Space tiles, lit or not: round its hull a ship is
/// see-through.
///
/// `known_glyph` says whether the atlas already holds a glyph; glyphs it
/// does not are returned in [`FrameBatch::new_glyphs`] for upload.
pub fn build_frame(
    assets: &mut RenderAssets,
    snapshot: &RenderSnapshot,
    camera: &Camera,
    known_glyph: &dyn Fn(u64) -> bool,
) -> Result<FrameBatch, GraphicsError> {
    let mut nothing_kept = BatchCache::default();
    build_frame_with(assets, &mut nothing_kept, snapshot, camera, known_glyph)
}

/// [`build_frame`], using again what `cache` kept of the frame before.
pub fn build_frame_with(
    assets: &mut RenderAssets,
    cache: &mut BatchCache,
    snapshot: &RenderSnapshot,
    camera: &Camera,
    known_glyph: &dyn Fn(u64) -> bool,
) -> Result<FrameBatch, GraphicsError> {
    let mut batch = FrameBatch::default();
    let mut quads = cache.begin_quads();
    cache.push_background(assets, snapshot, camera, &mut quads);
    let others = other_stacks(snapshot);
    let own = stack_views(snapshot, snapshot);
    let mut layers = layers_back_to_front(&others, &own, Uprights::own(&snapshot.grids));
    batch.light = cache.begin(assets, &mut layers, !assets.per_tile_light);
    let mut above = Vec::new();
    for (i, l) in layers.iter().enumerate() {
        cache.push_ground(assets, i, l, camera, &mut quads);
        above.clear();
        if let Some(font) = &mut assets.font {
            let mut glyphs = Glyphs {
                known: known_glyph,
                new: &mut batch.new_glyphs,
            };
            push_screens(font, l, camera, &mut glyphs, &mut above)?;
        }
        push_above(assets, l, camera, &mut above);
        quads.push(&above);
    }
    (batch.quads, batch.same_quads) = quads.done();
    push_dabs(&snapshot.shots, Pose::IDENTITY, &mut batch.quads);
    if let Some(field) = &snapshot.grids.sight {
        push_sight(field, camera, &mut batch.quads);
    }
    batch.world_quads = batch.quads.len();
    if !assets.no_effects {
        batch.effects = Effects::of(&layers, camera);
        // From the front: the background, which has none, is at the back.
        batch.effects.glow = batch.quads.iter().rev().any(|q| q.image.is_glow());
        batch.effects.vision = snapshot.vision;
    }

    if cache.push_ui(snapshot, camera, &mut batch.quads) {
        return Ok(batch);
    }
    if let Some(font) = &mut assets.font {
        let (width, height) = camera.viewport();
        let mut canvas = QuadCanvas {
            quads: &mut batch.quads,
            glyphs: Glyphs {
                known: known_glyph,
                new: &mut batch.new_glyphs,
            },
            width,
            height,
            scale: camera.scale(),
        };
        if !snapshot.ui.is_empty() {
            // Sprite icons come from the atlas (QuadCanvas::draw_picture).
            draw_ui(&snapshot.ui, camera, font, &mut canvas, None)?;
        }
        draw_debug_text(&snapshot.debug_text, font, &mut canvas)?;
    }
    cache.keep_ui(snapshot, camera, &batch);
    Ok(batch)
}

/// Lay out every drawn layer's light in one atlas, with each layer's
/// region, for its tiles to be lit per pixel.
fn light_layers(
    assets: &RenderAssets,
    layers: &[DrawLayer],
) -> (LightAtlas, Vec<Option<LightRegion>>) {
    let snapshots: Vec<&RenderSnapshot> = layers.iter().map(|l| l.layer).collect();
    let (mut atlas, regions) =
        LightAtlas::build(&snapshots, |s, idx| assets.tilemap.blocks_light(s, idx));
    if assets.no_effects {
        atlas.still_air();
    }
    (atlas, regions)
}

/// Whole tiles of a grid at `pose` that can be on screen:
/// `(x0, y0, x1, y1)`, end exclusive, not clamped to any map.
pub fn visible_tiles(camera: &Camera, pose: Pose) -> (i32, i32, i32, i32) {
    let (l, t, r, b) = camera.view_rect();
    let corners = [(l, t), (r, t), (l, b), (r, b)].map(|(x, y)| pose.unapply(x, y));
    let min_x = corners.iter().map(|c| c.0).fold(f32::MAX, f32::min);
    let max_x = corners.iter().map(|c| c.0).fold(f32::MIN, f32::max);
    let min_y = corners.iter().map(|c| c.1).fold(f32::MAX, f32::min);
    let max_y = corners.iter().map(|c| c.1).fold(f32::MIN, f32::max);
    (
        min_x.floor() as i32 - 1,
        min_y.floor() as i32 - 1,
        max_x.ceil() as i32,
        max_y.ceil() as i32,
    )
}

/// The space background: the Space tile image repeated over the whole
/// view, fixed to the world (it turns when the camera turns), at the light
/// level of empty space. Without a Space sprite, one screen-filling quad of
/// the Space colour.
pub fn push_background(
    assets: &RenderAssets,
    snapshot: &RenderSnapshot,
    camera: &Camera,
    quads: &mut Vec<Quad>,
) {
    let level = background_level(snapshot.lighting_enabled);
    let space = TileVisual::Space;
    if assets.tilemap.tile_sprite(space).is_none() {
        let (w, h) = camera.viewport();
        let color = assets.tilemap.space_color(level);
        quads.push(Quad::solid(
            Space::Screen,
            [0.0, 0.0, w as f32, h as f32],
            color,
        ));
        return;
    }
    let pose = Pose::from_transform(&snapshot.grids.world_pose);
    let (x0, y0, x1, y1) = visible_tiles(camera, pose);
    let image = ImageKey::Tile(space.index() as u8, Heading::S);
    for ty in y0..y1 {
        for tx in x0..x1 {
            let (x, y) = (tx as f32, ty as f32);
            let mut quad = Quad::image(Space::World, [x, y, x + 1.0, y + 1.0], image);
            quad.mul = light_mul(level);
            quad.pose = pose;
            quads.push(quad);
        }
    }
}

/// Construction sites: the site overlay (or an outline), standing up
/// along `up` like the tiles.
pub(super) fn push_sites(
    assets: &RenderAssets,
    snapshot: &RenderSnapshot,
    camera: &Camera,
    pose: Pose,
    up: Pose,
    quads: &mut Vec<Quad>,
) {
    let turns = pose.turns_to(up);
    let px = 1.0 / camera.zoom();
    for site in &snapshot.sites {
        let first = quads.len();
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
        let site_pose = match turns {
            0 => pose,
            _ => pose.upright_about(up, x + 0.5, y + 0.5),
        };
        for quad in &mut quads[first..] {
            quad.pose = site_pose;
        }
    }
}

/// [`Canvas`] that records screen-space quads instead of pixels.
struct QuadCanvas<'a> {
    quads: &'a mut Vec<Quad>,
    glyphs: Glyphs<'a>,
    width: u32,
    height: u32,
    /// Screen pixels to one of the canvas's.
    scale: f32,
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
        // Whole pixels of the screen, at least one.
        let edge = |v: i32| (v as f32 * self.scale).round();
        let span = |at: i32, long: u32| {
            let from = edge(at);
            let to = edge(at + long as i32).max(from + 1.0);
            (from / self.scale, to / self.scale)
        };
        let ((x0, x1), (y0, y1)) = (span(x, w), span(y, h));
        let rect = [x0, y0, x1, y1];
        self.quads.push(Quad::solid(Space::Screen, rect, color));
    }

    /// One quad, which the shader draws.
    fn draw_shape(&mut self, shape: &Shape) {
        self.quads.push(Quad::shape(shape));
    }

    /// From the atlas, as a screen quad.
    fn draw_picture(
        &mut self,
        cell: Cell,
        _image: Option<&crate::render::graphics::sprite_loader::Sprite>,
        rect: Rect,
        (r, g, b): (u8, u8, u8),
    ) {
        let edges = [rect.x, rect.y, rect.right(), rect.bottom()];
        self.quads.push(Quad {
            mul: [r, g, b, 255],
            ..Quad::image(Space::Screen, edges.map(|v| v as f32), cell.into())
        });
    }

    fn glyph_scale(&self) -> f32 {
        self.scale
    }

    fn wants_coverage(&self, key: u64) -> bool {
        self.glyphs.wants(key)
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
        self.glyphs.offer(key, w, h, coverage);
        let own = |v: f32| v / self.scale;
        let (x, y) = (left as f32, top as f32);
        let mut quad = Quad::image(
            Space::Screen,
            [x, y, x + w as f32, y + h as f32].map(own),
            ImageKey::Glyph(key),
        );
        quad.mul = [color.r, color.g, color.b, color.a];
        self.quads.push(quad);
        Ok(())
    }
}

/// Every image key a frame's quads use, for tests and atlas checks.
pub fn used_images(batch: &FrameBatch) -> HashSet<ImageKey> {
    batch.quads.iter().map(|q| q.image).collect()
}

mod coats;
mod dabs;
mod effects;
mod entities;
mod ghosts;
pub mod glow;
mod kept;
mod layers;
mod paint;
mod pose;
mod screens;
mod shapes;
mod sight;
mod steady;
mod tiles;

pub use coats::push_coats;
pub use dabs::push_dabs;
pub use effects::{Distortion, Effects, MAX_DISTORTIONS};
pub use entities::{push_entities, Shine};
pub use ghosts::push_ghosts;
pub use kept::BatchCache;
pub use layers::{
    fade, layers_back_to_front, other_stacks, push_above, push_grid, push_ground, push_layer_tiles,
    stack_views, DrawLayer, OtherStack, Uprights,
};
pub use paint::push_paint;
pub use pose::Pose;
pub use screens::draw_screens;
use screens::{push_screens, Glyphs};
pub use shapes::push_shapes;
pub use sight::push_sight;
pub use tiles::{push_tiles, TilesAt};

#[cfg(test)]
mod layer_tests;
#[cfg(test)]
mod tests;
