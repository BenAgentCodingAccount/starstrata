// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Tilemap renderer: draws tiles from a [`RenderSnapshot`] into a
//! [`FrameBuffer`] using the [`Camera`] world-to-screen transform.
//!
//! Gated behind `#[cfg(feature = "graphics")]`.

#[cfg(feature = "graphics")]
use crate::game::world::TileKind;
#[cfg(feature = "graphics")]
use crate::render::graphics::camera::Camera;
#[cfg(feature = "graphics")]
use crate::render::graphics::framebuffer::{Color, FrameBuffer};
#[cfg(feature = "graphics")]
use crate::render::graphics_errors::GraphicsError;
#[cfg(feature = "graphics")]
use crate::render::snapshot::RenderSnapshot;

/// Draws tiles from a [`RenderSnapshot`] into a [`FrameBuffer`] using a
/// [`Camera`] world-to-screen transform.
///
/// Each tile is rendered as a solid-colored axis-aligned rectangle. Walls use
/// `wall_color` and floors use `floor_color`. The visible world region is
/// obtained from [`Camera::view_rect`] and used to cull tiles outside the
/// viewport; only tiles whose screen rect overlaps the framebuffer are drawn.
#[derive(Debug)]
#[cfg(feature = "graphics")]
pub struct TilemapRenderer {
    wall_color: Color,
    floor_color: Color,
    /// Fixed tile pixel size, if overridden by user config. `None` means
    /// auto-compute from the camera zoom (existing behavior).
    tile_size_px: Option<u32>,
}

#[cfg(feature = "graphics")]
impl TilemapRenderer {
    /// Creates a new renderer with default colors:
    /// - wall: dark gray (80, 80, 90, 255)
    /// - floor: light gray (200, 200, 200, 255)
    /// - tile_size_px: None (auto-compute from camera zoom)
    pub fn new() -> Self {
        Self {
            wall_color: Color {
                r: 80,
                g: 80,
                b: 90,
                a: 255,
            },
            floor_color: Color {
                r: 200,
                g: 200,
                b: 200,
                a: 255,
            },
            tile_size_px: None,
        }
    }

    /// Sets a fixed tile pixel size. When `Some(px)`, each tile is drawn as
    /// `px`×`px` screen pixels regardless of camera zoom. When `None`, tile
    /// size equals `camera.zoom()` (existing behavior).
    pub fn set_tile_size_px(&mut self, px: u32) {
        self.tile_size_px = Some(px);
    }

    /// Returns the fixed tile pixel size, if one has been set.
    pub fn tile_size_px(&self) -> Option<u32> {
        self.tile_size_px
    }

    /// Sets the colors used for wall and floor tiles.
    pub fn set_colors(&mut self, wall: Color, floor: Color) {
        self.wall_color = wall;
        self.floor_color = floor;
    }

    /// Draws all visible tiles from `snapshot` into `fb` using `camera`'s
    /// world-to-screen transform.
    ///
    /// The visible world region is obtained from [`Camera::view_rect`]. Each
    /// tile inside that region is mapped to screen space via
    /// [`Camera::world_to_screen`] and drawn with [`FrameBuffer::fill_rect`].
    /// Tiles whose screen rect does not overlap the framebuffer are skipped.
    ///
    /// Returns an error if any `fill_rect` call rejects a rectangle extending
    /// past the framebuffer bounds; the error is propagated rather than
    /// swallowed.
    pub fn draw(
        &mut self,
        snapshot: &RenderSnapshot,
        camera: &Camera,
        fb: &mut FrameBuffer,
    ) -> Result<(), GraphicsError> {
        if snapshot.width == 0 || snapshot.height == 0 {
            return Ok(());
        }

        let (view_left, view_top, view_right, view_bottom) = camera.view_rect();

        // One world tile maps to `tile_px` screen pixels in each dimension.
        // Use the fixed tile pixel size from user config when set, otherwise
        // fall back to the camera zoom (existing auto-compute behavior).
        let tile_px: f32 = self
            .tile_size_px
            .map(|px| px as f32)
            .unwrap_or_else(|| camera.zoom());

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

        for ty in start_ty..end_ty {
            for tx in start_tx..end_tx {
                let idx = (ty as usize) * (snapshot.width as usize) + (tx as usize);
                let kind = snapshot.tiles.get(idx).copied().unwrap_or(TileKind::Floor);
                let color = match kind {
                    TileKind::Wall => self.wall_color,
                    TileKind::Floor => self.floor_color,
                    TileKind::Door => self.wall_color,
                    TileKind::Airlock => self.wall_color,
                    TileKind::Machine => self.floor_color,
                    TileKind::Storage => self.floor_color,
                    TileKind::Cable => self.floor_color,
                };

                // World-space tile center -> screen space.
                let (sx, sy) = camera.world_to_screen(tx as f32 + 0.5, ty as f32 + 0.5);

                let half = tile_px / 2.0;
                let rect_left = sx - half;
                let rect_top = sy - half;
                let rect_right = sx + half;
                let rect_bottom = sy + half;

                // Cull tiles whose screen rect does not overlap the framebuffer.
                if rect_right <= 0.0 || rect_bottom <= 0.0 || rect_left >= fb_w || rect_top >= fb_h
                {
                    continue;
                }

                // Clamp to framebuffer bounds (inclusive-exclusive rect).
                let x = rect_left.max(0.0).floor() as u32;
                let y = rect_top.max(0.0).floor() as u32;
                let end_x = rect_right.min(fb_w).ceil() as u32;
                let end_y = rect_bottom.min(fb_h).ceil() as u32;

                let w = end_x.saturating_sub(x);
                let h = end_y.saturating_sub(y);
                if w == 0 || h == 0 {
                    continue;
                }

                fb.fill_rect(x, y, w, h, color)?;
            }
        }

        Ok(())
    }
}

#[cfg(feature = "graphics")]
impl Default for TilemapRenderer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_snapshot(w: u32, h: u32) -> RenderSnapshot {
        RenderSnapshot {
            tiles: vec![TileKind::Floor; (w * h) as usize],
            width: w,
            height: h,
            player_position: None,
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![],
        }
    }

    #[test]
    fn new_default_colors_draw_floor() {
        let mut r = TilemapRenderer::new();
        let mut fb = FrameBuffer::new(10, 10).unwrap();
        let cam = Camera::new(10, 10);
        let snap = make_snapshot(1, 1);
        let _ = r.draw(&snap, &cam, &mut fb);
        assert_eq!(
            fb.pixel(5, 5),
            Some(Color {
                r: 200,
                g: 200,
                b: 200,
                a: 255,
            })
        );
    }

    #[test]
    fn set_colors_changes_wall_and_floor() {
        let mut r = TilemapRenderer::new();
        r.set_colors(
            Color {
                r: 10,
                g: 20,
                b: 30,
                a: 255,
            },
            Color {
                r: 40,
                g: 50,
                b: 60,
                a: 255,
            },
        );
        let mut fb = FrameBuffer::new(10, 10).unwrap();
        let cam = Camera::new(10, 10);
        let mut snap = make_snapshot(1, 1);
        snap.tiles[0] = TileKind::Wall;
        let _ = r.draw(&snap, &cam, &mut fb);
        assert_eq!(
            fb.pixel(5, 5),
            Some(Color {
                r: 10,
                g: 20,
                b: 30,
                a: 255,
            })
        );
    }

    #[test]
    fn draw_fills_visible_tiles() {
        let mut r = TilemapRenderer::new();
        let mut fb = FrameBuffer::new(4, 4).unwrap();
        let cam = Camera::new(4, 4);
        // view rect: (-2,-2) to (2,2). Tile (0,0) center world (0.5,0.5)
        // -> screen (2.5, 2.5), rect covers pixels (2,2)..(3,3).
        let mut snap = make_snapshot(3, 3);
        snap.tiles[0] = TileKind::Wall; // (0,0)
        snap.tiles[1] = TileKind::Wall; // (1,0)
        let _ = r.draw(&snap, &cam, &mut fb);
        assert_eq!(
            fb.pixel(2, 2),
            Some(Color {
                r: 80,
                g: 80,
                b: 90,
                a: 255,
            })
        );
    }

    #[test]
    fn view_rect_culling_skips_out_of_view_tiles() {
        let mut r = TilemapRenderer::new();
        let mut fb = FrameBuffer::new(4, 4).unwrap();
        // Camera positioned far away so no tiles are in view.
        let mut cam = Camera::new(4, 4);
        cam.set_position(1000.0, 1000.0);
        let mut snap = make_snapshot(3, 3);
        for t in &mut snap.tiles {
            *t = TileKind::Wall;
        }
        let res = r.draw(&snap, &cam, &mut fb);
        assert!(res.is_ok());
        // Framebuffer should remain transparent black (nothing drawn).
        assert!(fb.as_bytes().iter().all(|&b| b == 0));
    }
}
