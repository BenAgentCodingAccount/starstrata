// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Sprite renderer: draws [`RenderEntity`] sprites from a
//! [`RenderSnapshot`](crate::render::snapshot::RenderSnapshot) into a
//! [`FrameBuffer`](crate::render::graphics::framebuffer::FrameBuffer) using a
//! [`Camera`](crate::render::graphics::camera::Camera) world-to-screen transform.
//!
//! Gated behind `#[cfg(feature = "graphics")]`.

#![cfg(feature = "graphics")]

mod defaults;
mod labels;

use std::collections::HashMap;

use crate::game::heading::Heading;
use crate::render::graphics::camera::Camera;
use crate::render::graphics::framebuffer::{Color, FrameBuffer};
use crate::render::graphics::heading_images::{slot, HeadingImages};
use crate::render::graphics::sprite_loader::{draw_sprite_scaled_clipped, Sprite};
use crate::render::graphics_errors::GraphicsError;
use crate::render::lighting::{drawn_level, DarkenedCache};
use crate::render::snapshot::{RenderEntity, RenderSnapshot, SpriteId};

/// Definition for how a sprite should be drawn relative to its entity tile.
///
/// - `size_tiles`: The sprite's size in tiles (width, height). A value of (1.0, 1.0)
///   means the sprite covers exactly one tile.
/// - `anchor`: The point within the sprite's rectangle (as a fraction of its
///   width/height from the top-left) that aligns with the entity's foot point
///   (world `x + 0.5, y + 1.0`: the bottom-centre of the entity's tile).
///   Default is `(0.5, 1.0)`, centred horizontally with the sprite's bottom
///   edge on the tile's bottom edge, so a 1x1 sprite exactly covers its tile
///   and a taller sprite stands on its tile and reaches up into the tile
///   above.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpriteDef {
    /// Size of the sprite in tiles (width, height).
    pub size_tiles: (f32, f32),
    /// Anchor point within the sprite (0.0-1.0 from top-left).
    pub anchor: (f32, f32),
}

impl Default for SpriteDef {
    fn default() -> Self {
        SpriteDef {
            size_tiles: (1.0, 1.0),
            anchor: (0.5, 1.0),
        }
    }
}

/// Registered images, one per heading, with their draw definition.
#[derive(Debug)]
struct RegisteredSprite {
    images: HeadingImages,
    def: SpriteDef,
}

/// The darkened-cache slot of sprite `id`'s image for `heading`.
fn cache_slot(id: SpriteId, heading: Heading) -> usize {
    id as usize * 4 + slot(heading)
}

/// Draws registered sprite textures into a [`FrameBuffer`] for each entity in
// a [`RenderSnapshot`](crate::render::snapshot::RenderSnapshot), translating
// world positions to screen positions via a [`Camera`].
///
/// Sprites are keyed by [`SpriteId`]. Entities whose sprite id is not
/// registered are skipped silently. Entities entirely outside the camera's
/// view rect are culled before drawing.
#[derive(Debug)]
pub struct SpriteRenderer {
    sprites: HashMap<SpriteId, RegisteredSprite>,
    /// Pre-darkened copies of each registered sprite, one per light level
    /// (0-15), keyed by sprite id. Built as sprites register.
    entity_cache: DarkenedCache,
}

impl SpriteRenderer {
    /// Creates an empty [`SpriteRenderer`] with no registered sprites.
    pub fn new() -> Self {
        SpriteRenderer {
            sprites: HashMap::new(),
            entity_cache: DarkenedCache::new(),
        }
    }

    /// Registers a sprite texture under `id` using the default definition
    /// (size 1x1 tiles, anchor at bottom-center).
    ///
    /// Returns `true` if the sprite was inserted, `false` if `id` was already
    /// registered (the existing sprite is left untouched).
    pub fn register_sprite(&mut self, id: SpriteId, sprite: Sprite) -> bool {
        self.register_sprite_with_def(id, sprite, SpriteDef::default())
    }

    /// Registers a sprite texture under `id` with a custom [`SpriteDef`].
    ///
    /// Returns `true` if the sprite was inserted, `false` if `id` was already
    /// registered (the existing sprite is left untouched).
    pub fn register_sprite_with_def(
        &mut self,
        id: SpriteId,
        sprite: Sprite,
        def: SpriteDef,
    ) -> bool {
        self.register_images(id, HeadingImages::single(sprite), def)
    }

    /// Registers per-heading images under `id` with a custom [`SpriteDef`].
    ///
    /// Returns `true` if inserted, `false` if `id` was already registered
    /// (the existing images are left untouched).
    pub fn register_images(&mut self, id: SpriteId, images: HeadingImages, def: SpriteDef) -> bool {
        if self.sprites.contains_key(&id) {
            return false;
        }
        // Precompute the darkened copies of every image.
        for (heading, sprite) in images.images() {
            self.entity_cache
                .register(cache_slot(id, heading), sprite.clone());
        }
        self.sprites.insert(id, RegisteredSprite { images, def });
        true
    }

    /// The registered default (south) image and its definition for `id`, if
    /// any.
    pub fn sprite(&self, id: SpriteId) -> Option<(&Sprite, SpriteDef)> {
        self.sprites.get(&id).map(|rs| (rs.images.south(), rs.def))
    }

    /// The registered images and definition for `id`, if any.
    pub fn images(&self, id: SpriteId) -> Option<(&HeadingImages, SpriteDef)> {
        self.sprites.get(&id).map(|rs| (&rs.images, rs.def))
    }

    /// Every registered sprite id, in no particular order.
    pub fn sprite_ids(&self) -> impl Iterator<Item = SpriteId> + '_ {
        self.sprites.keys().copied()
    }

    /// Draws every entity in `snapshot` whose sprite is registered and whose
    /// screen rectangle overlaps the camera's view rect.
    ///
    /// Entities are drawn in ascending layer order, with a stable sort by
    /// `(layer, position.1)` so that within a layer, entities lower on screen
    /// (higher y) are drawn later, in front. A character draws its sprite
    /// layers ([`RenderEntity::sprites`]: body and gear) bottom to top at
    /// its position; a layer whose sprite is not registered is skipped, so
    /// with no gear art only the body draws.
    ///
    /// Unregistered sprite ids are drawn as a solid magenta (#FF00FF) square,
    /// one tile in size, instead of being skipped.
    ///
    /// Returns the first blitting error encountered.
    pub fn draw(
        &self,
        snapshot: &RenderSnapshot,
        camera: &Camera,
        fb: &mut FrameBuffer,
    ) -> Result<(), GraphicsError> {
        let max_x = fb.width().saturating_sub(1);
        let max_y = fb.height().saturating_sub(1);

        // Entities whose own sprite is registered, sorted by (layer,
        // position.1) so within a layer, entities lower on screen (higher
        // y) are drawn later.
        let mut entities_with_sprites: Vec<&RenderEntity> = snapshot
            .entities
            .iter()
            .filter(|entity| self.sprites.contains_key(&entity.sprite))
            .collect();

        // Stable sort by (layer, position.1) — lower layers first, then lower y first
        entities_with_sprites.sort_by(|a, b| {
            a.layer
                .cmp(&b.layer)
                .then_with(|| a.position.1.cmp(&b.position.1))
        });

        // Magenta color for unregistered sprites
        let magenta = Color {
            r: 255,
            g: 0,
            b: 255,
            a: 255,
        };

        for entity in entities_with_sprites {
            for &id in entity.sprites() {
                if let Some(rs) = self.sprites.get(&id) {
                    self.draw_one(snapshot, camera, fb, entity, id, rs)?;
                }
            }
        }

        // Draw magenta fallback for entities with unregistered sprites
        for entity in &snapshot.entities {
            if self.sprites.contains_key(&entity.sprite) {
                continue;
            }

            let wx = entity.position.0 as f32 + entity.spot.in_tiles().0 + 0.5;
            let wy = entity.position.1 as f32 + entity.spot.in_tiles().1 + 1.0;

            if !camera.world_point_visible(wx, wy) {
                continue;
            }

            let (screen_x_f, screen_y_f) = camera.world_to_screen(wx, wy);

            // A 1-tile magenta square standing on the foot point (the
            // bottom middle of the entity's tile), as the GPU draws it
            let tile_px = camera.zoom().round() as u32;
            let screen_x = (screen_x_f - tile_px as f32 / 2.0)
                .clamp(0.0, max_x as f32)
                .round() as u32;
            let screen_y = (screen_y_f - tile_px as f32)
                .clamp(0.0, max_y as f32)
                .round() as u32;

            fb.fill_rect(screen_x, screen_y, tile_px, tile_px, magenta)?;
        }

        Ok(())
    }
}

impl SpriteRenderer {
    /// Draw sprite `id` (registered as `rs`) at `entity`'s position, facing
    /// its heading, unless it is off screen.
    fn draw_one(
        &self,
        snapshot: &RenderSnapshot,
        camera: &Camera,
        fb: &mut FrameBuffer,
        entity: &RenderEntity,
        id: SpriteId,
        rs: &RegisteredSprite,
    ) -> Result<(), GraphicsError> {
        let pick = rs.images.pick(entity.heading);
        let (sprite, _) = rs.images.sprite_for(entity.heading);
        let def = &rs.def;
        // The foot point is the bottom-centre of the entity's tile: every
        // sprite stands on the bottom edge of the tile it is on.
        let foot_x = entity.position.0 as f32 + entity.spot.in_tiles().0 + 0.5;
        let foot_y = entity.position.1 as f32 + entity.spot.in_tiles().1 + 1.0;

        // Compute sprite's screen rect for culling.
        let (size_w, size_h) = def.size_tiles;
        let (anchor_x, anchor_y) = def.anchor;
        let sprite_w = sprite.width() as f32;
        let sprite_h = sprite.height() as f32;

        // Target size in screen pixels: size_tiles * zoom
        let target_w = size_w * camera.zoom();
        let target_h = size_h * camera.zoom();

        // Uniform scale to fit target size
        let scale_x = target_w / sprite_w;
        let scale_y = target_h / sprite_h;
        let scale = scale_x.min(scale_y);

        // Scaled sprite dimensions
        let scaled_w = (sprite_w * scale).round();
        let scaled_h = (sprite_h * scale).round();

        // Foot point in screen space
        let (foot_sx, foot_sy) = camera.world_to_screen(foot_x, foot_y);

        // Anchor point in scaled sprite coordinates
        let anchor_px = scaled_w * anchor_x;
        let anchor_py = scaled_h * anchor_y;

        // Top-left corner of sprite in screen space
        let screen_x_f = foot_sx - anchor_px;
        let screen_y_f = foot_sy - anchor_py;

        // Cull: check if sprite's screen rect overlaps framebuffer
        let left = screen_x_f;
        let top = screen_y_f;
        let right = screen_x_f + scaled_w;
        let bottom = screen_y_f + scaled_h;
        if !camera.screen_rect_visible(left, top, right, bottom) {
            return Ok(());
        }

        // Clamp to framebuffer bounds for drawing
        let screen_x = screen_x_f.round() as i32;
        let screen_y = screen_y_f.round() as i32;

        // Light level for the entity's tile; lighting off (F6) means level 15.
        let entity_idx =
            (entity.position.1 as usize) * (snapshot.width as usize) + (entity.position.0 as usize);
        let level = drawn_level(snapshot, entity_idx);
        // Draw the darkened copy when available; otherwise the original
        // sprite, so the alpha-blended path is unchanged.
        let draw_sprite = self
            .entity_cache
            .get(cache_slot(id, pick.image), level)
            .unwrap_or(sprite);

        // Draw sprite with clipping
        draw_sprite_scaled_clipped(draw_sprite, screen_x, screen_y, scale, fb, pick.flip_x)
    }
}

impl Default for SpriteRenderer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod layer_tests;
#[cfg(test)]
mod tests;
