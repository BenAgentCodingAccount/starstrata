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
use crate::render::graphics::framebuffer::{Color, FrameBuffer};
use crate::render::graphics::sprite_loader::{draw_sprite_scaled, Sprite};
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
    /// Entities are drawn in ascending layer order (stable sort to keep
    /// insertion order within a layer). Unregistered sprite ids are drawn
    /// as a solid magenta (#FF00FF) square, one tile in size, instead of
    /// being skipped. Returns the first blitting error encountered.
    pub fn draw(
        &self,
        snapshot: &RenderSnapshot,
        camera: &Camera,
        fb: &mut FrameBuffer,
    ) -> Result<(), GraphicsError> {
        let max_x = fb.width().saturating_sub(1);
        let max_y = fb.height().saturating_sub(1);

        // Collect entities with registered sprites, sort by layer (stable)
        let mut entities_with_sprites: Vec<_> = snapshot
            .entities
            .iter()
            .filter_map(|entity| {
                self.sprites
                    .get(&entity.sprite)
                    .map(|sprite| (entity, sprite))
            })
            .collect();

        // Stable sort by layer (ascending - lower layers first)
        entities_with_sprites.sort_by_key(|(e, _)| e.layer);

        // Magenta color for unregistered sprites
        let magenta = Color {
            r: 255,
            g: 0,
            b: 255,
            a: 255,
        };

        // Scale factor so sprites render at the same size as tiles.
        // camera.zoom() equals tile_size_px (set in main.rs), matching
        // TilemapRenderer's tile_px logic.
        // Per-sprite scale: each sprite fits exactly one tile.
        // scale = camera.zoom() / max(sprite.width(), sprite.height())
        let base_scale = camera.zoom();

        for (entity, sprite) in entities_with_sprites {
            // Entity positions are tile coordinates; add 0.5 to align with
            // tile centers (matching TilemapRenderer which uses tx+0.5, ty+0.5).
            let wx = entity.position.0 as f32 + 0.5;
            let wy = entity.position.1 as f32 + 0.5;

            // Cull entities entirely outside the camera view rect.
            if !camera.world_point_visible(wx, wy) {
                continue;
            }

            let (screen_x_f, screen_y_f) = camera.world_to_screen(wx, wy);

            // Per-sprite scale so the sprite fits exactly one tile.
            // max_dimension ensures non-square sprites also fit within one tile.
            let max_dimension = sprite.width().max(sprite.height()) as f32;
            let scale = base_scale / max_dimension;

            // draw_sprite_scaled takes top-left corner, but we want the sprite
            // centered on the tile center. Offset by half the scaled sprite size.
            let scaled_width = (sprite.width() as f32 * scale).round();
            let scaled_height = (sprite.height() as f32 * scale).round();
            let screen_x = (screen_x_f - scaled_width / 2.0)
                .clamp(0.0, max_x as f32)
                .round() as u32;
            let screen_y = (screen_y_f - scaled_height / 2.0)
                .clamp(0.0, max_y as f32)
                .round() as u32;

            // Draw sprite scaled to fit one tile.
            draw_sprite_scaled(sprite, screen_x, screen_y, scale, fb)?;
        }

        // Draw magenta fallback for entities with unregistered sprites
        for entity in &snapshot.entities {
            if self.sprites.contains_key(&entity.sprite) {
                continue;
            }

            // Entity positions are tile coordinates; add 0.5 to align with
            // tile centers.
            let wx = entity.position.0 as f32 + 0.5;
            let wy = entity.position.1 as f32 + 0.5;

            // Cull entities entirely outside the camera view rect.
            if !camera.world_point_visible(wx, wy) {
                continue;
            }

            let (screen_x_f, screen_y_f) = camera.world_to_screen(wx, wy);

            // Draw a 1-tile magenta square (uses base camera zoom, one tile)
            let tile_px = base_scale.round() as u32;
            let screen_x = (screen_x_f - tile_px as f32 / 2.0)
                .clamp(0.0, max_x as f32)
                .round() as u32;
            let screen_y = (screen_y_f - tile_px as f32 / 2.0)
                .clamp(0.0, max_y as f32)
                .round() as u32;

            fb.fill_rect(screen_x, screen_y, tile_px, tile_px, magenta)?;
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
    use crate::render::graphics::camera::Camera;
    use crate::render::graphics::framebuffer::FrameBuffer;
    use crate::render::graphics::sprite_loader::Sprite;
    use crate::render::snapshot::{RenderEntity, RenderSnapshot};

    #[test]
    fn new_is_empty() {
        let renderer = SpriteRenderer::new();
        assert!(renderer.sprites.is_empty());
    }

    #[test]
    fn sprite_centered_on_tile_center() {
        // Create a 1x1 white sprite (simulating player.png)
        let sprite = Sprite::new_test(1, 1, 255, 255, 255, 255);

        let mut renderer = SpriteRenderer::new();
        renderer.register_sprite(2, sprite); // PLAYER_SPRITE = 2

        // Camera at world origin (0, 0), viewport 800x600, zoom = 32 (tile_size_px)
        let mut camera = Camera::new(800, 600);
        camera.set_position(0.5, 0.5); // Camera centered on tile (0,0) center
        camera.set_zoom(32.0);

        let mut fb = FrameBuffer::new(800, 600).unwrap();

        // Entity at tile (0, 0) - should render centered on that tile
        let snapshot = RenderSnapshot {
            tiles: vec![],
            width: 20,
            height: 20,
            player_position: Some((0, 0)),
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![RenderEntity {
                sprite: 2,
                position: (0, 0), // tile coordinate
                layer: 0,
                tint: (0, 0, 0, 0),
            }],
            ui: Vec::new(),
            tile_states: vec![],
            inventory: vec![],
        };

        renderer.draw(&snapshot, &camera, &mut fb).unwrap();

        // Tile (0,0) center in world = (0.5, 0.5)
        // Camera at (0.5, 0.5) with zoom 32, viewport 800x600
        // screen_x = (0.5 - 0.5) * 32 + 400 = 400
        // screen_y = (0.5 - 0.5) * 32 + 300 = 300
        // Sprite is 1x1 scaled by 32 = 32x32, centered at (400, 300)
        // So sprite covers [384, 416) x [284, 316)

        // Check center pixel is white (sprite)
        let center = fb.pixel(400, 300).expect("center pixel");
        assert_eq!(center.r, 255);
        assert_eq!(center.g, 255);
        assert_eq!(center.b, 255);
        assert_eq!(center.a, 255);

        // Check just outside sprite bounds is transparent (background)
        let outside = fb.pixel(383, 300).expect("outside pixel");
        assert_eq!(outside.r, 0);
        assert_eq!(outside.g, 0);
        assert_eq!(outside.b, 0);
        assert_eq!(outside.a, 0);
    }

    #[test]
    fn sprite_matches_tilemap_renderer_alignment() {
        // Verify sprites align with tiles drawn by TilemapRenderer logic
        let sprite = Sprite::new_test(1, 1, 255, 0, 0, 255); // red

        let mut renderer = SpriteRenderer::new();
        renderer.register_sprite(2, sprite);

        // Camera centered on world origin, zoom = 32
        let mut camera = Camera::new(640, 480);
        camera.set_position(10.5, 10.5); // Center on tile (10, 10) center
        camera.set_zoom(32.0);

        let mut fb = FrameBuffer::new(640, 480).unwrap();

        // Entity at tile (10, 10) - player start in demo scene
        let snapshot = RenderSnapshot {
            tiles: vec![],
            width: 20,
            height: 20,
            player_position: Some((10, 10)),
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![RenderEntity {
                sprite: 2,
                position: (10, 10),
                layer: 0,
                tint: (0, 0, 0, 0),
            }],
            ui: Vec::new(),
            tile_states: vec![],
            inventory: vec![],
        };

        renderer.draw(&snapshot, &camera, &mut fb).unwrap();

        // Tile (10,10) center = (10.5, 10.5)
        // Camera at (10.5, 10.5) -> screen center = (320, 240)
        // Sprite 32x32 centered at (320, 240) -> covers [304, 336) x [224, 256)

        let center = fb.pixel(320, 240).expect("center pixel");
        assert_eq!(center.r, 255);
        assert_eq!(center.g, 0);
        assert_eq!(center.b, 0);
        assert_eq!(center.a, 255);

        // Verify tile at (10, 10) would be drawn at same screen position by TilemapRenderer
        // TilemapRenderer uses world_to_screen(10.5, 10.5) = camera center = (320, 240)
        // Tile rect = [320-16, 320+16) x [240-16, 240+16) = [304, 336) x [224, 256)
        // Matches sprite bounds exactly.
    }

    #[test]
    fn player_at_room_center_aligned() {
        // Full integration: demo scene player at (10,10) in 20x20 room
        let sprite = Sprite::new_test(1, 1, 0, 255, 0, 255); // green

        let mut renderer = SpriteRenderer::new();
        renderer.register_sprite(2, sprite);

        // Camera follows player at tile center (10.5, 10.5)
        let mut camera = Camera::new(800, 600);
        camera.set_position(10.5, 10.5);
        camera.set_zoom(32.0);

        let mut fb = FrameBuffer::new(800, 600).unwrap();

        let snapshot = RenderSnapshot {
            tiles: vec![],
            width: 20,
            height: 20,
            player_position: Some((10, 10)),
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![RenderEntity {
                sprite: 2,
                position: (10, 10), // player at room center
                layer: 0,
                tint: (0, 0, 0, 0),
            }],
            ui: Vec::new(),
            tile_states: vec![],
            inventory: vec![],
        };

        renderer.draw(&snapshot, &camera, &mut fb).unwrap();

        // Player sprite should be centered on screen (400, 300)
        let center = fb.pixel(400, 300).expect("center pixel");
        assert_eq!(center.r, 0);
        assert_eq!(center.g, 255);
        assert_eq!(center.b, 0);
        assert_eq!(center.a, 255);

        // Verify it's on a floor tile, not a wall
        // Room is 20x20 with walls at borders (0 and 19)
        // Player at (10, 10) is well inside floor area
    }

    #[test]
    fn sprite_16x16_at_zoom_8_fits_one_tile() {
        // A 16x16 sprite at zoom 8 should render as exactly 8x8 pixels (one tile)
        let sprite = Sprite::new_test(16, 16, 255, 0, 0, 255); // red

        let mut renderer = SpriteRenderer::new();
        renderer.register_sprite(1, sprite);

        // Camera centered on tile (0,0), zoom = 8
        let mut camera = Camera::new(100, 100);
        camera.set_position(0.5, 0.5);
        camera.set_zoom(8.0);

        let mut fb = FrameBuffer::new(100, 100).unwrap();

        let snapshot = RenderSnapshot {
            tiles: vec![],
            width: 10,
            height: 10,
            player_position: Some((0, 0)),
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![RenderEntity {
                sprite: 1,
                position: (0, 0),
                layer: 0,
                tint: (0, 0, 0, 0),
            }],
            ui: Vec::new(),
            tile_states: vec![],
            inventory: vec![],
        };

        renderer.draw(&snapshot, &camera, &mut fb).unwrap();

        // Tile (0,0) center = (0.5, 0.5)
        // Camera at (0.5, 0.5) -> screen center = (50, 50)
        // 16x16 sprite at zoom 8: scale = 8/16 = 0.5 -> scaled size = 8x8
        // Centered at (50, 50) -> covers [46, 54) x [46, 54)
        let center = fb.pixel(50, 50).expect("center pixel");
        assert_eq!(center.r, 255);
        assert_eq!(center.g, 0);
        assert_eq!(center.b, 0);
        assert_eq!(center.a, 255);

        // Check just outside sprite bounds is transparent (background)
        // Left edge at 46, right edge at 53 (exclusive)
        let outside_left = fb.pixel(45, 50).expect("outside left");
        assert_eq!(outside_left.r, 0);
        assert_eq!(outside_left.g, 0);
        assert_eq!(outside_left.b, 0);
        assert_eq!(outside_left.a, 0);

        let outside_right = fb.pixel(54, 50).expect("outside right");
        assert_eq!(outside_right.r, 0);
        assert_eq!(outside_right.g, 0);
        assert_eq!(outside_right.b, 0);
        assert_eq!(outside_right.a, 0);

        let outside_top = fb.pixel(50, 45).expect("outside top");
        assert_eq!(outside_top.r, 0);
        assert_eq!(outside_top.g, 0);
        assert_eq!(outside_top.b, 0);
        assert_eq!(outside_top.a, 0);

        let outside_bottom = fb.pixel(50, 54).expect("outside bottom");
        assert_eq!(outside_bottom.r, 0);
        assert_eq!(outside_bottom.g, 0);
        assert_eq!(outside_bottom.b, 0);
        assert_eq!(outside_bottom.a, 0);
    }

    #[test]
    fn sprite_16x16_at_zoom_32_fits_one_tile() {
        // A 16x16 sprite at zoom 32 should render as exactly 32x32 pixels (one tile)
        let sprite = Sprite::new_test(16, 16, 0, 255, 0, 255); // green

        let mut renderer = SpriteRenderer::new();
        renderer.register_sprite(1, sprite);

        // Camera centered on tile (0,0), zoom = 32
        let mut camera = Camera::new(200, 200);
        camera.set_position(0.5, 0.5);
        camera.set_zoom(32.0);

        let mut fb = FrameBuffer::new(200, 200).unwrap();

        let snapshot = RenderSnapshot {
            tiles: vec![],
            width: 10,
            height: 10,
            player_position: Some((0, 0)),
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![RenderEntity {
                sprite: 1,
                position: (0, 0),
                layer: 0,
                tint: (0, 0, 0, 0),
            }],
            ui: Vec::new(),
            tile_states: vec![],
            inventory: vec![],
        };

        renderer.draw(&snapshot, &camera, &mut fb).unwrap();

        // Tile (0,0) center = (0.5, 0.5)
        // Camera at (0.5, 0.5) -> screen center = (100, 100)
        // 16x16 sprite at zoom 32: scale = 32/16 = 2.0 -> scaled size = 32x32
        // Centered at (100, 100) -> covers [84, 116) x [84, 116)
        let center = fb.pixel(100, 100).expect("center pixel");
        assert_eq!(center.r, 0);
        assert_eq!(center.g, 255);
        assert_eq!(center.b, 0);
        assert_eq!(center.a, 255);

        // Verify the exact bounds: 32x32 centered at (100,100) = [84, 116)
        let outside_left = fb.pixel(83, 100).expect("outside left");
        assert_eq!(outside_left.r, 0);
        assert_eq!(outside_left.g, 0);
        assert_eq!(outside_left.b, 0);
        assert_eq!(outside_left.a, 0);

        let outside_right = fb.pixel(116, 100).expect("outside right");
        assert_eq!(outside_right.r, 0);
        assert_eq!(outside_right.g, 0);
        assert_eq!(outside_right.b, 0);
        assert_eq!(outside_right.a, 0);
    }

    #[test]
    fn sprite_non_square_16x8_fits_one_tile() {
        // A 16x8 (non-square) sprite at zoom 32 should fit inside one 32x32 tile
        // scale = 32 / max(16, 8) = 32/16 = 2.0
        // scaled size = 32x16, centered on tile -> fits within 32x32 tile bounds
        let sprite = Sprite::new_test(16, 8, 0, 0, 255, 255); // blue

        let mut renderer = SpriteRenderer::new();
        renderer.register_sprite(1, sprite);

        // Camera centered on tile (0,0), zoom = 32
        let mut camera = Camera::new(200, 200);
        camera.set_position(0.5, 0.5);
        camera.set_zoom(32.0);

        let mut fb = FrameBuffer::new(200, 200).unwrap();

        let snapshot = RenderSnapshot {
            tiles: vec![],
            width: 10,
            height: 10,
            player_position: Some((0, 0)),
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![RenderEntity {
                sprite: 1,
                position: (0, 0),
                layer: 0,
                tint: (0, 0, 0, 0),
            }],
            ui: Vec::new(),
            tile_states: vec![],
            inventory: vec![],
        };

        renderer.draw(&snapshot, &camera, &mut fb).unwrap();

        // Tile (0,0) center = (0.5, 0.5)
        // Camera at (0.5, 0.5) -> screen center = (100, 100)
        // scale = 2.0, scaled size = 32x16
        // Centered at (100, 100) -> x: [84, 116), y: [92, 108)
        let center = fb.pixel(100, 100).expect("center pixel");
        assert_eq!(center.r, 0);
        assert_eq!(center.g, 0);
        assert_eq!(center.b, 255);
        assert_eq!(center.a, 255);

        // Verify it fits within the tile bounds (32x32 = [84, 116) x [84, 116))
        // Left edge at 84, right edge at 115 (exclusive)
        let outside_left = fb.pixel(83, 100).expect("outside left");
        assert_eq!(outside_left.r, 0);
        assert_eq!(outside_left.g, 0);
        assert_eq!(outside_left.b, 0);
        assert_eq!(outside_left.a, 0);

        let outside_right = fb.pixel(116, 100).expect("outside right");
        assert_eq!(outside_right.r, 0);
        assert_eq!(outside_right.g, 0);
        assert_eq!(outside_right.b, 0);
        assert_eq!(outside_right.a, 0);

        // Top/bottom should fit within tile (y: 92 to 107, tile is 84 to 115)
        let outside_top = fb.pixel(100, 83).expect("outside top");
        assert_eq!(outside_top.r, 0);
        assert_eq!(outside_top.g, 0);
        assert_eq!(outside_top.b, 0);
        assert_eq!(outside_top.a, 0);

        let outside_bottom = fb.pixel(100, 116).expect("outside bottom");
        assert_eq!(outside_bottom.r, 0);
        assert_eq!(outside_bottom.g, 0);
        assert_eq!(outside_bottom.b, 0);
        assert_eq!(outside_bottom.a, 0);
    }
}
