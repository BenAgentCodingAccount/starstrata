// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Tilemap renderer: draws tiles from a [`RenderSnapshot`] into a
//! [`FrameBuffer`] using the [`Camera`] world-to-screen transform.
//!
//! Gated behind `#[cfg(feature = "graphics")]`.

#[cfg(feature = "graphics")]
use crate::game::world::{TileKind, TileState};
#[cfg(feature = "graphics")]
use crate::render::graphics::camera::Camera;
#[cfg(feature = "graphics")]
use crate::render::graphics::framebuffer::{Color, FrameBuffer};
#[cfg(feature = "graphics")]
use crate::render::graphics_errors::GraphicsError;
#[cfg(feature = "graphics")]
use crate::render::snapshot::RenderSnapshot;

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
    /// Style for each of the 7 TileKinds (indexed by discriminant).
    styles: [TileStyle; 7],
    /// Style for open doors.
    door_open_style: TileStyle,
    /// Style for unsealed airlocks.
    airlock_unsealed_style: TileStyle,
}

#[cfg(feature = "graphics")]
impl TilemapRenderer {
    /// Creates a new renderer with default styles for all 7 TileKinds:
    /// - Wall: Solid #28283C (40, 40, 60, 255)
    /// - Floor: Plating with base #DCD7C8 (220, 215, 200), line #C8C2B2 (200, 194, 178), every 2
    /// - Door (closed): Solid #B5651D (181, 101, 29, 255)
    /// - Door (open): Solid #E8C9A0 (232, 201, 160, 255)
    /// - Airlock (sealed): Solid #C0392B (192, 57, 43, 255)
    /// - Airlock (unsealed): Solid #F1948A (241, 148, 138, 255)
    /// - Machine: Solid #2E86C1 (46, 134, 193, 255)
    /// - Storage: Solid #7D6608 (125, 102, 8, 255)
    /// - Cable: Solid #F1C40F (241, 196, 15, 255)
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
                    r: 241,
                    g: 196,
                    b: 15,
                    a: 255,
                }), // Cable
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

    /// Sets the colors used for wall and floor tiles (backward compatible).
    /// For full control over all 7 tile kinds, use `set_style`.
    pub fn set_colors(&mut self, wall: Color, floor: Color) {
        self.styles[TileKind::Wall as usize] = TileStyle::Solid(wall);
        self.styles[TileKind::Floor as usize] = TileStyle::Solid(floor);
    }

    /// Draws all visible tiles from `snapshot` into `fb` using `camera`'s
    /// world-to-screen transform.
    ///
    /// The visible world region is obtained from [`Camera::view_rect`]. Each
    /// tile inside that region is mapped to screen space via
    /// [`Camera::world_to_screen`] and drawn with [`FrameBuffer::fill_rect`] or
    /// [`FrameBuffer::blend_rect`] for the Plating style. Tiles whose screen
    /// rect does not overlap the framebuffer are skipped.
    ///
    /// Tile rectangles are computed from **rounded integer edges** for
    /// seam-free rendering: the left edge of tile (tx, ty) is the rounded
    /// screen X of its left world edge, and the right edge is the rounded
    /// screen X of its right world edge. Neighboring tiles share an edge
    /// exactly (no gaps, no overlap) at any zoom level.
    ///
    /// Returns an error if any `fill_rect` or `blend_rect` call rejects a
    /// rectangle extending past the framebuffer bounds; the error is
    /// propagated rather than swallowed.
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
                let state = snapshot.tile_states.get(idx).and_then(|s| *s);

                // Compute tile screen rect from rounded integer edges for seam-free rendering.
                // Left edge of tile (tx, ty) in screen space:
                let left_world_x = tx as f32;
                let right_world_x = (tx + 1) as f32;
                let top_world_y = ty as f32;
                let bottom_world_y = (ty + 1) as f32;

                let (screen_left, screen_top) = camera.world_to_screen(left_world_x, top_world_y);
                let (screen_right, screen_bottom) =
                    camera.world_to_screen(right_world_x, bottom_world_y);

                // Round to integer pixel boundaries for seam-free rendering.
                let x = screen_left.round() as i32;
                let y = screen_top.round() as i32;
                let right_x = screen_right.round() as i32;
                let bottom_y = screen_bottom.round() as i32;

                // Cull tiles whose screen rect does not overlap the framebuffer.
                if right_x <= 0 || bottom_y <= 0 || x >= fb_w as i32 || y >= fb_h as i32 {
                    continue;
                }

                // Clamp to framebuffer bounds (inclusive-exclusive rect).
                let x = x.max(0) as u32;
                let y = y.max(0) as u32;
                let end_x = right_x.min(fb_w as i32) as u32;
                let end_y = bottom_y.min(fb_h as i32) as u32;

                let w = end_x.saturating_sub(x);
                let h = end_y.saturating_sub(y);
                if w == 0 || h == 0 {
                    continue;
                }

                // Select the appropriate style based on tile kind and state.
                let style = match (kind, state) {
                    (TileKind::Door, Some(TileState::Door { open: true })) => self.door_open_style,
                    (TileKind::Airlock, Some(TileState::Airlock { sealed: false })) => {
                        self.airlock_unsealed_style
                    }
                    _ => self.styles[kind as usize],
                };

                // Draw according to the tile's style.
                match style {
                    TileStyle::Solid(color) => {
                        fb.fill_rect(x, y, w, h, color)?;
                    }
                    TileStyle::Plating { base, line, every } => {
                        // Only draw lines if tile is large enough (>= 6px).
                        if w >= 6 && h >= 6 {
                            // Fill base color.
                            fb.fill_rect(x, y, w, h, base)?;

                            // Draw horizontal lines at top edge of tiles where ty % every == 0.
                            if ty % every == 0 {
                                fb.fill_rect(x, y, w, 1, line)?;
                            }
                            // Draw vertical lines at left edge of tiles where tx % every == 0.
                            if tx % every == 0 {
                                fb.fill_rect(x, y, 1, h, line)?;
                            }
                        } else {
                            // Too small for lines, just draw base color.
                            fb.fill_rect(x, y, w, h, base)?;
                        }
                    }
                }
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
