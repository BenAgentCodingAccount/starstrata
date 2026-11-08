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
    door_color: Color,
    airlock_color: Color,
    machine_color: Color,
    storage_color: Color,
    cable_color: Color,
    /// Fixed tile pixel size, if overridden by user config. `None` means
    /// auto-compute from the camera zoom (existing behavior).
    tile_size_px: Option<u32>,
}

#[cfg(feature = "graphics")]
impl TilemapRenderer {
    /// Creates a new renderer with default colors for all 7 TileKinds:
    /// - Wall: #28283C (40, 40, 60, 255)
    /// - Floor: #DCD7C8 (220, 215, 200, 255)
    /// - Door: #B5651D (181, 101, 29, 255)
    /// - Airlock: #C0392B (192, 57, 43, 255)
    /// - Machine: #2E86C1 (46, 134, 193, 255)
    /// - Storage: #7D6608 (125, 102, 8, 255)
    /// - Cable: #F1C40F (241, 196, 15, 255)
    /// - tile_size_px: None (auto-compute from camera zoom)
    pub fn new() -> Self {
        Self {
            wall_color: Color {
                r: 40,
                g: 40,
                b: 60,
                a: 255,
            },
            floor_color: Color {
                r: 220,
                g: 215,
                b: 200,
                a: 255,
            },
            door_color: Color {
                r: 181,
                g: 101,
                b: 29,
                a: 255,
            },
            airlock_color: Color {
                r: 192,
                g: 57,
                b: 43,
                a: 255,
            },
            machine_color: Color {
                r: 46,
                g: 134,
                b: 193,
                a: 255,
            },
            storage_color: Color {
                r: 125,
                g: 102,
                b: 8,
                a: 255,
            },
            cable_color: Color {
                r: 241,
                g: 196,
                b: 15,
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

    /// Sets the colors used for wall and floor tiles (backward compatible).
    /// For full control over all 7 tile kinds, set the fields directly.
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
        &self,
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
                    TileKind::Door => self.door_color,
                    TileKind::Airlock => self.airlock_color,
                    TileKind::Machine => self.machine_color,
                    TileKind::Storage => self.storage_color,
                    TileKind::Cable => self.cable_color,
                };

                // World-space tile center -> screen space.
                let (sx, sy) = camera.world_to_screen(tx as f32 + 0.5, ty as f32 + 0.5);

                let half = tile_px / 2.0;
                let rect_left = sx - half;
                let rect_top = sy - half;
                let rect_right = sx + half;
                let rect_bottom = sy + half;

                // Cull tiles whose screen rect does not overlap the framebuffer.
                if !camera.screen_rect_visible(rect_left, rect_top, rect_right, rect_bottom) {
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
