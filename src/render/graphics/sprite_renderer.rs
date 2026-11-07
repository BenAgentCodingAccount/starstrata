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

use std::collections::HashMap;

use crate::render::graphics::camera::Camera;
use crate::render::graphics::framebuffer::FrameBuffer;
use crate::render::graphics::sprite_loader::{draw_sprite, Sprite};
use crate::render::graphics_errors::GraphicsError;
use crate::render::snapshot::{RenderSnapshot, SpriteId};

/// Draws registered sprite textures into a [`FrameBuffer`] for each entity in
/// a [`RenderSnapshot`], translating world positions to screen positions via a
/// [`Camera`].
///
/// Sprites are keyed by [`SpriteId`]. Entities whose sprite id is not
/// registered are skipped silently. Entities entirely outside the camera's
/// view rect are culled before drawing.
#[derive(Debug)]
pub struct SpriteRenderer {
    sprites: HashMap<SpriteId, Sprite>,
}

impl SpriteRenderer {
    /// Creates an empty [`SpriteRenderer`] with no registered sprites.
    pub fn new() -> Self {
        SpriteRenderer {
            sprites: HashMap::new(),
        }
    }

    /// Registers a sprite texture under `id`.
    ///
    /// Returns `true` if the sprite was inserted, `false` if `id` was already
    /// registered (the existing sprite is left untouched).
    pub fn register_sprite(&mut self, id: SpriteId, sprite: Sprite) -> bool {
        self.sprites.insert(id, sprite).is_none()
    }

    /// Draws every entity in `snapshot` whose sprite is registered and whose
    /// world position lies within `camera`'s view rect.
    ///
    /// Each entity's world position is converted to screen coordinates with
    /// [`Camera::world_to_screen`], then blitted with
    /// [`SpriteLoader::draw_sprite`]. Unregistered sprite ids are skipped
    /// silently. Returns the first blitting error encountered.
    pub fn draw(
        &self,
        snapshot: &RenderSnapshot,
        camera: &Camera,
        fb: &mut FrameBuffer,
    ) -> Result<(), GraphicsError> {
        let max_x = fb.width().saturating_sub(1);
        let max_y = fb.height().saturating_sub(1);

        for entity in &snapshot.entities {
            let sprite = match self.sprites.get(&entity.sprite) {
                Some(sprite) => sprite,
                None => continue,
            };

            let wx = entity.position.0 as f32;
            let wy = entity.position.1 as f32;

            // Cull entities entirely outside the camera view rect.
            if !camera.world_point_visible(wx, wy) {
                continue;
            }

            let (screen_x_f, screen_y_f) = camera.world_to_screen(wx, wy);

            // Round to pixel coordinates and clamp into buffer bounds so the
            // sprite origin is always a valid [`FrameBuffer`] origin.
            let screen_x = screen_x_f.clamp(0.0, max_x as f32).round() as u32;
            let screen_y = screen_y_f.clamp(0.0, max_y as f32).round() as u32;

            draw_sprite(sprite, screen_x, screen_y, fb)?;
        }

        Ok(())
    }
}

impl Default for SpriteRenderer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_is_empty() {
        let renderer = SpriteRenderer::new();
        assert!(renderer.sprites.is_empty());
    }
}
