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

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use crate::game::heading::Heading;
use crate::render::atmos_colors::{band_color, OVERLAY_ALPHA};
use crate::render::graphics::camera::Camera;
use crate::render::graphics::canvas::Canvas;
use crate::render::graphics::frame::{draw_debug_text, RenderAssets};
use crate::render::graphics::framebuffer::Color;
pub use crate::render::graphics::tilemap_renderer::TilePass;
use crate::render::graphics::tilemap_renderer::{background_level, TileVisual};
use crate::render::graphics::tilemap_renderer::{
    unpowered_machines, SpriteSlot, TileSource, TileStyle, MACHINE_OFF_DIM, SITE_BAR_TICKS,
    SITE_BUILD_BAR, SITE_DECONSTRUCT_BAR, SITE_OUTLINE,
};
use crate::render::graphics::ui_draw::draw_ui;
use crate::render::graphics_errors::GraphicsError;
use crate::render::lighting::brightness;
use crate::render::snapshot::{GridLayer, RenderSnapshot, SpriteId};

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
    /// A tile visual's image for a heading, by
    /// [`crate::render::graphics::tilemap_renderer::TileVisual::index`].
    Tile(u8, Heading),
    /// A cable variant sprite, by connection mask.
    Cable(u8),
    /// An open-space ledge overlay, by side mask.
    Ledge(u8),
    /// An entity sprite's image for a heading (see
    /// [`crate::render::graphics::heading_images::HeadingImages`]).
    Entity(SpriteId, Heading),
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
    /// For world quads: where the quad's grid sits in the frame.
    pub pose: Pose,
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
            pose: Pose::IDENTITY,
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
pub(super) fn light_mul(level: u8) -> [u8; 4] {
    let m = brightness(level);
    [m, m, m, 255]
}

/// Build the quads for one frame.
///
/// Layers, back to front:
/// 1. the space background, fixed to the world;
/// 2. lit Space tiles (light crossing from a lamp) of every grid;
/// 3. each other grid's tiles, sites and entities, at its pose;
/// 4. the snapshot grid's tiles, sites and entities (no transform);
/// 5. UI and debug text.
///
/// Each grid is drawn as its stack ([`stack_views`]): the levels seen
/// through its holes, then its own level. All grids' layers are drawn
/// together by depth, deepest first ([`layers_back_to_front`]).
///
/// Lit space comes before any solid tile so a grid next to a lit window
/// is never hidden under it.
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
    let quads = &mut batch.quads;
    push_background(assets, snapshot, camera, quads);
    let others = other_stacks(snapshot);
    let own = stack_views(snapshot, snapshot);
    let own_up = Pose::turn(snapshot.grids.sprite_up);
    let layers = layers_back_to_front(&others, &own, own_up);
    for l in &layers {
        push_tiles(
            assets,
            l.layer,
            camera,
            l.pose,
            l.up,
            TilePass::LitSpace,
            quads,
        );
    }
    for l in &layers {
        push_grid(assets, l.layer, camera, l.pose, l.up, quads);
    }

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

/// A layer's snapshot with the frame's presentation toggles (overlay mode
/// and lighting), which the main loop sets on the top snapshot only.
fn with_toggles<'a>(top: &RenderSnapshot, s: &'a RenderSnapshot) -> Cow<'a, RenderSnapshot> {
    if s.atmos_overlay == top.atmos_overlay && s.lighting_enabled == top.lighting_enabled {
        Cow::Borrowed(s)
    } else {
        let mut s = s.clone();
        s.atmos_overlay = top.atmos_overlay;
        s.lighting_enabled = top.lighting_enabled;
        Cow::Owned(s)
    }
}

/// The layers a grid is drawn as, back to front: the levels seen below it
/// ([`RenderSnapshot::below`]), deepest first, then the grid's own level,
/// each with the frame's presentation toggles from `top`.
pub fn stack_views<'a>(
    top: &RenderSnapshot,
    grid: &'a RenderSnapshot,
) -> Vec<Cow<'a, RenderSnapshot>> {
    grid.below
        .iter()
        .rev()
        .chain(std::iter::once(grid))
        .map(|s| with_toggles(top, s))
        .collect()
}

/// One layer of one grid to draw, and where.
pub struct DrawLayer<'a> {
    /// Where the grid sits in the snapshot grid's frame.
    pub pose: Pose,
    /// The layer.
    pub layer: &'a RenderSnapshot,
    /// Which way its sprites stand up in the frame (a turn only): the
    /// root of its grid's dock tree ([`GridLayer::sprite_up`]).
    pub up: Pose,
    /// Whether it is the snapshot grid's own (drawn unturned).
    pub own: bool,
}

/// Another grid, ready to draw: where it sits, which way its sprites stand
/// up, and its layers ([`stack_views`]).
pub struct OtherStack<'a> {
    /// Where the grid sits in the snapshot grid's frame.
    pub pose: Pose,
    /// Which way its sprites stand up in the frame.
    pub up: Pose,
    /// Its layers, back to front.
    pub stack: Vec<Cow<'a, RenderSnapshot>>,
}

/// Every layer of every grid, back to front: by depth below the viewer's
/// level, deepest first, and at each depth the other grids in id order,
/// then the snapshot grid. Drawing all grids' layers together by depth
/// keeps a deck from covering a ship flying above it, and a ship below
/// from covering the decks above it.
pub fn layers_back_to_front<'a>(
    others: &'a [OtherStack<'a>],
    own: &'a [Cow<'a, RenderSnapshot>],
    own_up: Pose,
) -> Vec<DrawLayer<'a>> {
    let mut out: Vec<DrawLayer<'a>> = others
        .iter()
        .flat_map(|o| {
            o.stack.iter().map(move |layer| DrawLayer {
                pose: o.pose,
                up: o.up,
                layer,
                own: false,
            })
        })
        .chain(own.iter().map(|layer| DrawLayer {
            pose: Pose::IDENTITY,
            up: own_up,
            layer,
            own: true,
        }))
        .collect();
    // Stable: equal depths keep grid order.
    out.sort_by_key(|l| std::cmp::Reverse(l.layer.depth));
    out
}

/// Every other grid's pose, sprite "up" and [`stack_views`], in id order.
pub fn other_stacks(top: &RenderSnapshot) -> Vec<OtherStack<'_>> {
    top.grids
        .others
        .iter()
        .map(|l: &GridLayer| OtherStack {
            pose: Pose::from_transform(&l.pose),
            up: Pose::turn(l.sprite_up),
            stack: stack_views(top, &l.snapshot),
        })
        .collect()
}

/// A grid's solid tiles, construction sites and entities, at `pose`, its
/// images (tiles, sites and sprites) standing up along `up`.
pub fn push_grid(
    assets: &RenderAssets,
    snapshot: &RenderSnapshot,
    camera: &Camera,
    pose: Pose,
    up: Pose,
    quads: &mut Vec<Quad>,
) {
    push_tiles(assets, snapshot, camera, pose, up, TilePass::Solid, quads);
    push_sites(assets, snapshot, camera, pose, up, quads);
    push_entities(assets, snapshot, camera, pose, up, quads);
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

/// Tiles in view for one pass, plus the overlay on unpowered machines
/// without art.
///
/// Each tile's image stands up along `up`, its dock tree's up (see
/// [`GridLayer::sprite_up`]). On a grid docked a quarter turn round, a tile
/// is drawn turned about its centre to `up`, with the image for its heading
/// (and cable or ledge connections) turned the same quarter turns: a helm
/// facing the ship's nose, on a ship docked upside down, shows its
/// facing-down image the right way up. Tiles stay squares in place, so the
/// grid still lines up. On a root grid, or a free-flying one, `up` is the
/// grid's own turn and tiles turn with it.
pub fn push_tiles(
    assets: &RenderAssets,
    snapshot: &RenderSnapshot,
    camera: &Camera,
    pose: Pose,
    up: Pose,
    pass: TilePass,
    quads: &mut Vec<Quad>,
) {
    if snapshot.width == 0 || snapshot.height == 0 {
        return;
    }
    let (x0, y0, x1, y1) = visible_tiles(camera, pose);
    let start_tx = x0.max(0) as u32;
    let end_tx = (x1.max(0) as u32).min(snapshot.width);
    let start_ty = y0.max(0) as u32;
    let end_ty = (y1.max(0) as u32).min(snapshot.height);

    let unpowered = unpowered_machines(snapshot);
    let mode = snapshot.atmos_overlay;
    let px = 1.0 / camera.zoom();
    // Plating lines need a tile at least 6 px across.
    let plating_lines = camera.zoom().round() >= 6.0;
    let turns = pose.turns_to(up);
    // Where one tile's quads go: turned to `up` about its centre.
    let tile_pose = |x: f32, y: f32| match turns {
        0 => pose,
        _ => pose.upright_about(up, x + 0.5, y + 0.5),
    };

    for ty in start_ty..end_ty {
        for tx in start_tx..end_tx {
            let look = assets
                .tilemap
                .tile_look_turned(snapshot, tx, ty, &unpowered, turns);
            if !pass.wants(snapshot, tx, ty, &look) {
                continue;
            }
            let (x, y) = (tx as f32, ty as f32);
            let rect = [x, y, x + 1.0, y + 1.0];
            let first = quads.len();
            match look.source {
                TileSource::Sprite(slot) => {
                    let image = match slot {
                        SpriteSlot::Tile(visual, heading) => {
                            ImageKey::Tile(visual.index() as u8, heading)
                        }
                        SpriteSlot::Cable(mask) => ImageKey::Cable(mask),
                        SpriteSlot::Ledge(mask) => ImageKey::Ledge(mask),
                    };
                    let mut quad = Quad::image(Space::World, rect, image);
                    quad.flip_x = look.flip_x;
                    match look.band {
                        Some(band) => {
                            let (r, g, b) = band_color(mode, band);
                            quad.tint = [r, g, b, OVERLAY_ALPHA];
                        }
                        None => quad.mul = light_mul(look.level),
                    }
                    quads.push(quad);
                }
                TileSource::Nothing => {}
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
            let tp = tile_pose(x, y);
            for quad in &mut quads[first..] {
                quad.pose = tp;
            }
        }
    }
}

/// Construction sites: the site overlay (or an outline) and a progress bar,
/// standing up along `up` like the tiles (the bar along the bottom as the
/// player sees it).
fn push_sites(
    assets: &RenderAssets,
    snapshot: &RenderSnapshot,
    camera: &Camera,
    pose: Pose,
    up: Pose,
    quads: &mut Vec<Quad>,
) {
    let turns = pose.turns_to(up);
    let px = 1.0 / camera.zoom();
    let tile_px = camera.zoom().round() as u32;
    let bar_h = if tile_px < 8 { 1.0 } else { 2.0 } * px;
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

mod entities;
mod pose;

pub use entities::push_entities;
pub use pose::Pose;

#[cfg(test)]
mod tests;
