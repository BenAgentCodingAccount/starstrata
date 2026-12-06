// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Softbuffer renderer: real `softbuffer::Buffer` wrapper.
//!
//! Gated behind `#[cfg(feature = "graphics")]`. Wraps a `winit::window::Window`
//! and presents CPU-rendered frames from a [`crate::render::snapshot::RenderSnapshot`]
//! through a `softbuffer::Surface`/`softbuffer::Buffer`.
//!
//! The `softbuffer::Context` and `softbuffer::Surface` are created once
//! in `new()` and reused across frames. The surface is resized in `resize()`.

use std::io;
use std::path::Path;

#[cfg(feature = "graphics")]
use super::ui_draw::draw_ui;
#[cfg(feature = "graphics")]
use super::GraphicsRenderer;
use crate::game::world::TileKind;
use crate::render::atmos_colors::{
    pressure_color, temperature_color, tile_holds_air, AtmosOverlayMode, OVERLAY_ALPHA,
};
#[cfg(feature = "graphics")]
use crate::render::graphics::camera::Camera;
#[cfg(feature = "graphics")]
use crate::render::graphics::font_renderer::FontRenderer;
#[cfg(feature = "graphics")]
use crate::render::graphics::limits::{MAX_FRAMEBUFFER_BYTES, MAX_FRAMEBUFFER_DIMENSION};
#[cfg(feature = "graphics")]
use crate::render::graphics::sprite_loader::Sprite;
use crate::render::graphics::sprite_renderer::SpriteRenderer;
#[cfg(feature = "graphics")]
use crate::render::graphics::tilemap_renderer::TilemapRenderer;
#[cfg(feature = "graphics")]
use crate::render::graphics_errors::GraphicsError;
#[cfg(feature = "graphics")]
use crate::render::snapshot::RenderSnapshot;
#[cfg(feature = "graphics")]
use crate::render::{Color, FrameBuffer, RenderTarget};

/// Real softbuffer renderer wrapping `winit` + `softbuffer`.
///
/// Draws tiles via [`TilemapRenderer`], entities via [`SpriteRenderer`],
/// debug text via [`FontRenderer`], all positioned by [`Camera`], into a
/// [`FrameBuffer`], then copies the pixels to a `softbuffer::Buffer` and
/// calls `present()`.
///
/// The `softbuffer::Context` and `softbuffer::Surface` are created once
/// in `new()` and reused across frames. The surface is resized in `resize()`.
#[derive(Debug)]
#[cfg(feature = "graphics")]
pub struct SoftbufferRenderer {
    window: std::sync::Arc<winit::window::Window>,
    context: softbuffer::Context<std::sync::Arc<winit::window::Window>>,
    surface: softbuffer::Surface<
        std::sync::Arc<winit::window::Window>,
        std::sync::Arc<winit::window::Window>,
    >,
    framebuffer: FrameBuffer,
    camera: Camera,
    tilemap_renderer: TilemapRenderer,
    sprite_renderer: SpriteRenderer,
    font_renderer: Option<FontRenderer>,
    /// Optional `tiles/site.png` overlay drawn on construction site tiles.
    site_overlay: Option<Sprite>,
    width: u32,
    height: u32,
}

#[cfg(feature = "graphics")]
impl SoftbufferRenderer {
    /// Create a new renderer for `width` x `height` pixels backed by `window`.
    ///
    /// Validates dimensions against [`MAX_FRAMEBUFFER_DIMENSION`] and
    /// [`MAX_FRAMEBUFFER_BYTES`] before allocating any `softbuffer::Buffer`.
    pub fn new(
        window: winit::window::Window,
        width: u32,
        height: u32,
    ) -> Result<Self, GraphicsError> {
        if width == 0 {
            return Err(GraphicsError::SizeZero { dimension: "width" });
        }
        if height == 0 {
            return Err(GraphicsError::SizeZero {
                dimension: "height",
            });
        }
        if width > MAX_FRAMEBUFFER_DIMENSION || height > MAX_FRAMEBUFFER_DIMENSION {
            return Err(GraphicsError::InvalidFormat {
                format: "framebuffer dimensions exceed MAX_FRAMEBUFFER_DIMENSION",
            });
        }

        let bytes = (width as usize) * (height as usize) * 4;
        if bytes > MAX_FRAMEBUFFER_BYTES {
            return Err(GraphicsError::InvalidFormat {
                format: "framebuffer bytes exceed MAX_FRAMEBUFFER_BYTES",
            });
        }

        let framebuffer = FrameBuffer::new(width, height)?;
        let camera = Camera::new(width, height);

        let window = std::sync::Arc::new(window);
        let context = softbuffer::Context::new(std::sync::Arc::clone(&window))
            .map_err(|source| GraphicsError::BufferCreation { source })?;
        let mut surface = softbuffer::Surface::new(&context, std::sync::Arc::clone(&window))
            .map_err(|source| GraphicsError::BufferCreation { source })?;

        let width_nz = std::num::NonZeroU32::new(width)
            .ok_or(GraphicsError::SizeZero { dimension: "width" })?;
        let height_nz = std::num::NonZeroU32::new(height).ok_or(GraphicsError::SizeZero {
            dimension: "height",
        })?;
        surface
            .resize(width_nz, height_nz)
            .map_err(|source| GraphicsError::BufferCreation { source })?;

        Ok(Self {
            window,
            context,
            surface,
            framebuffer,
            camera,
            tilemap_renderer: TilemapRenderer::new(),
            sprite_renderer: SpriteRenderer::new(),
            font_renderer: None,
            site_overlay: None,
            width,
            height,
        })
    }

    /// Copy the current framebuffer into a `softbuffer::Buffer` and present it
    /// to the window surface.
    pub fn present(&mut self) -> Result<(), GraphicsError> {
        let width = std::num::NonZeroU32::new(self.width)
            .ok_or(GraphicsError::SizeZero { dimension: "width" })?;
        let height = std::num::NonZeroU32::new(self.height).ok_or(GraphicsError::SizeZero {
            dimension: "height",
        })?;
        self.surface
            .resize(width, height)
            .map_err(|source| GraphicsError::BufferCreation { source })?;

        let mut buffer = self
            .surface
            .buffer_mut()
            .map_err(|source| GraphicsError::BufferCreation { source })?;

        let src = self.framebuffer.as_softbuffer_pixels();
        if buffer.len() != src.len() {
            return Err(GraphicsError::InvalidFormat {
                format: "softbuffer buffer size does not match framebuffer",
            });
        }
        for (dst, &pixel) in buffer.iter_mut().zip(src.iter()) {
            *dst = pixel;
        }

        buffer
            .present()
            .map_err(|source| GraphicsError::PresentFailed { source, attempt: 1 })?;
        Ok(())
    }

    /// Draw one frame from `snapshot` into the surface and present it.
    ///
    /// Renders tiles via [`TilemapRenderer`], entities via [`SpriteRenderer`],
    /// UI elements via [`draw_ui`], and optional debug text via [`FontRenderer`],
    /// all positioned by [`Camera`], into the [`FrameBuffer`], then presents
    /// via [`Self::present`].
    pub fn draw(&mut self, snapshot: &RenderSnapshot) -> Result<(), GraphicsError> {
        let fb = &mut self.framebuffer;

        // Clear: dark background.
        let dark = Color {
            r: 30,
            g: 30,
            b: 35,
            a: 255,
        };
        fb.fill_rect(0, 0, self.width, self.height, dark)?;

        // Draw tiles through the camera-transformed tilemap renderer.
        self.tilemap_renderer.draw(snapshot, &self.camera, fb)?;

        // Draw construction site overlays and progress bars (after tiles,
        // before entities).
        crate::render::graphics::tilemap_renderer::draw_site_overlays(
            &snapshot.sites,
            &self.camera,
            fb,
            self.site_overlay.as_ref(),
        )?;

        // Draw the F5 atmosphere overlay (after tiles and site overlays,
        // before entities).
        let camera = &self.camera;
        Self::draw_atmos_overlay(snapshot, camera, fb)?;

        // Draw entities through the camera-transformed sprite renderer.
        self.sprite_renderer.draw(snapshot, &self.camera, fb)?;

        // Draw UI elements (panels, text, menus).
        if !snapshot.ui.is_empty() {
            if let Some(font_renderer) = &mut self.font_renderer {
                draw_ui(&snapshot.ui, &self.camera, font_renderer, fb)?;
            }
        }

        // Draw optional debug text overlay (for terminal renderer compatibility).
        if !snapshot.debug_text.is_empty() {
            if let Some(font_renderer) = &mut self.font_renderer {
                let white = Color {
                    r: 255,
                    g: 255,
                    b: 255,
                    a: 255,
                };
                // Draw each line separately, 18px apart
                for (i, line) in snapshot.debug_text.lines().enumerate() {
                    let y = 10 + (i as i32) * 18;
                    font_renderer.rasterize_text(line, 10, y, 16.0, white, fb)?;
                }
            }
        }

        self.present()
    }

    /// Draw the F5 atmosphere overlay as alpha-blended tints over the tiles
    /// that hold air (and Space tiles for the pressure overlay), at alpha
    /// [`OVERLAY_ALPHA`].
    ///
    /// This is presentation-only: it reads the overlay mode and per-tile
    /// atmosphere from the snapshot and never touches the simulation.
    pub fn draw_atmos_overlay(
        snapshot: &RenderSnapshot,
        camera: &Camera,
        fb: &mut FrameBuffer,
    ) -> Result<(), GraphicsError> {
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
                let holds = tile_holds_air(kind, state);

                // Pick the overlay colour for this tile, or None to skip it.
                let overlay = match snapshot.atmos_overlay {
                    AtmosOverlayMode::Off => None,
                    AtmosOverlayMode::Pressure => {
                        if holds {
                            let p = snapshot.atmos.pressure_pa.get(idx).copied().unwrap_or(0);
                            if p == 0 {
                                None // holds air but empty: vacuum, no tint
                            } else {
                                Some(pressure_color(p))
                            }
                        } else if kind == TileKind::Space {
                            Some(pressure_color(0)) // dark
                        } else {
                            None // wall / closed door / sealed airlock: no tint
                        }
                    }
                    AtmosOverlayMode::Temperature => {
                        if holds {
                            let t = snapshot.atmos.temperature_ck.get(idx).copied().unwrap_or(0);
                            Some(temperature_color(t))
                        } else {
                            None // empty tiles get no tint
                        }
                    }
                };

                let Some((r, g, b)) = overlay else {
                    continue;
                };

                // Compute the tile's screen rect from rounded integer edges.
                let (screen_left, screen_top) = camera.world_to_screen(tx as f32, ty as f32);
                let (screen_right, screen_bottom) =
                    camera.world_to_screen((tx + 1) as f32, (ty + 1) as f32);
                let left = screen_left.round() as i32;
                let top = screen_top.round() as i32;
                let right_x = screen_right.round() as i32;
                let bottom_y = screen_bottom.round() as i32;

                // Cull tiles whose screen rect does not overlap the framebuffer.
                if right_x <= 0 || bottom_y <= 0 || left >= fb_w as i32 || top >= fb_h as i32 {
                    continue;
                }

                let draw_x = left.max(0) as u32;
                let draw_y = top.max(0) as u32;
                let end_x = right_x.min(fb_w as i32) as u32;
                let end_y = bottom_y.min(fb_h as i32) as u32;
                let clip_w = end_x.saturating_sub(draw_x);
                let clip_h = end_y.saturating_sub(draw_y);
                if clip_w == 0 || clip_h == 0 {
                    continue;
                }

                let color = Color { r, g, b, a: 255 };
                fb.tint_rect(
                    draw_x as i32,
                    draw_y as i32,
                    clip_w,
                    clip_h,
                    color,
                    OVERLAY_ALPHA,
                );
            }
        }

        Ok(())
    }

    /// Resize the framebuffer to `width` x `height` pixels.
    ///
    /// Revalidates dimensions before reallocating. Leaves existing state
    /// unchanged if validation fails. The softbuffer surface is resized
    /// in this method.
    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), GraphicsError> {
        if width == 0 {
            return Err(GraphicsError::SizeZero { dimension: "width" });
        }
        if height == 0 {
            return Err(GraphicsError::SizeZero {
                dimension: "height",
            });
        }
        if width > MAX_FRAMEBUFFER_DIMENSION || height > MAX_FRAMEBUFFER_DIMENSION {
            // Clamp to max dimension while preserving aspect ratio
            let (new_w, new_h, _, _) =
                crate::render::graphics::camera::Camera::fit_framebuffer(width, height);
            return self.resize(new_w, new_h);
        }

        let bytes = (width as usize) * (height as usize) * 4;
        if bytes > MAX_FRAMEBUFFER_BYTES {
            return Err(GraphicsError::InvalidFormat {
                format: "framebuffer bytes exceed MAX_FRAMEBUFFER_BYTES",
            });
        }

        let framebuffer = FrameBuffer::new(width, height)?;
        self.camera.set_viewport(width, height);

        // Resize the softbuffer surface
        let width_nz = std::num::NonZeroU32::new(width)
            .ok_or(GraphicsError::SizeZero { dimension: "width" })?;
        let height_nz = std::num::NonZeroU32::new(height).ok_or(GraphicsError::SizeZero {
            dimension: "height",
        })?;
        self.surface
            .resize(width_nz, height_nz)
            .map_err(|source| GraphicsError::BufferCreation { source })?;

        self.framebuffer = framebuffer;
        self.width = width;
        self.height = height;
        Ok(())
    }

    /// Returns the current tracked width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Returns the current tracked height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Returns a mutable reference to the camera for pan/zoom control.
    pub fn camera_mut(&mut self) -> &mut Camera {
        &mut self.camera
    }

    /// Returns a mutable reference to the tilemap renderer for color tuning.
    pub fn tilemap_renderer_mut(&mut self) -> &mut TilemapRenderer {
        &mut self.tilemap_renderer
    }

    /// Returns a mutable reference to the sprite renderer for sprite registration.
    pub fn sprite_renderer_mut(&mut self) -> &mut SpriteRenderer {
        &mut self.sprite_renderer
    }

    /// Loads the optional `tiles/site.png` overlay sprite.
    ///
    /// A missing file leaves `site_overlay` as `None` with no warning: sites
    /// then draw a `#F1C40F` outline instead.
    pub fn load_site_overlay(&mut self, path: &Path) {
        if let Ok(sprite) = crate::render::graphics::sprite_loader::SpriteLoader::load_sprite(path)
        {
            self.site_overlay = Some(sprite);
        }
    }

    /// Loads a font from bytes and installs it as the debug-text renderer.
    ///
    /// Replaces any previously installed font. Font parsing is wrapped in
    /// `panic::catch_unwind` so malformed fonts map to [`GraphicsError::FontLoad`]
    /// rather than aborting.
    pub fn load_font(&mut self, font_bytes: &[u8]) -> Result<(), GraphicsError> {
        let font_renderer = FontRenderer::new(font_bytes)?;
        self.font_renderer = Some(font_renderer);
        Ok(())
    }
}

#[cfg(feature = "graphics")]
impl GraphicsRenderer for SoftbufferRenderer {
    fn draw(&mut self, snapshot: &RenderSnapshot) -> Result<(), GraphicsError> {
        self.draw(snapshot)
    }

    fn resize(&mut self, width: u32, height: u32) -> Result<(), GraphicsError> {
        self.resize(width, height)
    }

    fn width(&self) -> u32 {
        self.width()
    }

    fn height(&self) -> u32 {
        self.height()
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn camera_mut(&mut self) -> &mut Camera {
        &mut self.camera
    }
}

#[cfg(feature = "graphics")]
impl RenderTarget for SoftbufferRenderer {
    fn draw_snapshot(&mut self, snapshot: &RenderSnapshot) -> io::Result<()> {
        self.draw(snapshot)
            .map_err(|e| io::Error::other(e.to_string()))
    }

    fn resize(&mut self, width: u32, height: u32) -> io::Result<()> {
        self.resize(width, height)
            .map_err(|e| io::Error::other(e.to_string()))
    }

    fn width(&self) -> u32 {
        self.width()
    }

    fn height(&self) -> u32 {
        self.height()
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

#[cfg(all(feature = "graphics", test))]
mod tests {
    use super::*;
    use crate::game::world::TileKind;
    use crate::render::atmos_colors::AtmosOverlayMode;
    use crate::render::graphics::framebuffer::Color;
    use crate::render::snapshot::{AtmosView, PowerView, RenderSnapshot};

    fn camera_zoom_16() -> Camera {
        let mut camera = Camera::new(32, 32);
        camera.set_position(0.0, 0.0);
        camera.set_zoom(16.0);
        camera
    }

    /// Single floor tile with standard air at 20 °C, pressure overlay on.
    fn pressure_floor_snapshot() -> RenderSnapshot {
        RenderSnapshot {
            tiles: vec![TileKind::Floor],
            width: 1,
            height: 1,
            player_position: None,
            player_facing: None,
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![],
            ui: Vec::new(),
            tile_states: vec![None],
            inventory: vec![],
            ground_items: vec![],
            crew: vec![],
            power: PowerView::default(),
            atmos: AtmosView {
                pressure_pa: vec![101_325],
                temperature_ck: vec![29_315],
            },
            atmos_overlay: AtmosOverlayMode::Pressure,
            light: vec![],
            lighting_enabled: true,
            sites: vec![],
            site_menu: vec![],
            faced_site: None,
        }
    }

    #[test]
    fn draw_atmos_overlay_pressure_tints_floor_tile() {
        let snapshot = pressure_floor_snapshot();
        let camera = camera_zoom_16();
        let mut fb = FrameBuffer::new(32, 32).unwrap();
        // Base: floor tile colour.
        let floor = Color {
            r: 220,
            g: 215,
            b: 200,
            a: 255,
        };
        fb.fill_rect(16, 16, 16, 16, floor).unwrap();
        SoftbufferRenderer::draw_atmos_overlay(&snapshot, &camera, &mut fb).unwrap();
        // Floor #DCD7C8 blended with blue #2E86C1 at alpha 110. tint_rect uses
        // integer rounding (+127 before /255), so r rounds 144.94 up to 145;
        // within ±1 of blend_rect's 144.
        let expected = Color {
            r: 145,
            g: 180,
            b: 197,
            a: 255,
        };
        assert_eq!(fb.pixel(24, 24), Some(expected), "floor tile centre tinted");
    }

    #[test]
    fn draw_atmos_overlay_pressure_leaves_wall_unchanged() {
        let mut snapshot = pressure_floor_snapshot();
        snapshot.tiles[0] = TileKind::Wall;
        snapshot.atmos.pressure_pa[0] = 0; // walls hold no air
        let camera = camera_zoom_16();
        let mut fb = FrameBuffer::new(32, 32).unwrap();
        let wall = Color {
            r: 40,
            g: 40,
            b: 60,
            a: 255,
        };
        fb.fill_rect(16, 16, 16, 16, wall).unwrap();
        SoftbufferRenderer::draw_atmos_overlay(&snapshot, &camera, &mut fb).unwrap();
        assert_eq!(
            fb.pixel(24, 24),
            Some(wall),
            "wall tile unchanged under pressure overlay"
        );
    }

    #[test]
    fn draw_atmos_overlay_off_changes_nothing() {
        let mut snapshot = pressure_floor_snapshot();
        snapshot.atmos_overlay = AtmosOverlayMode::Off;
        let camera = camera_zoom_16();
        let mut fb = FrameBuffer::new(32, 32).unwrap();
        let floor = Color {
            r: 220,
            g: 215,
            b: 200,
            a: 255,
        };
        fb.fill_rect(16, 16, 16, 16, floor).unwrap();
        SoftbufferRenderer::draw_atmos_overlay(&snapshot, &camera, &mut fb).unwrap();
        assert_eq!(fb.pixel(24, 24), Some(floor), "overlay off changes nothing");
    }

    #[test]
    fn draw_atmos_overlay_temperature_tints_floor_tile() {
        let mut snapshot = pressure_floor_snapshot();
        snapshot.atmos_overlay = AtmosOverlayMode::Temperature;
        let camera = camera_zoom_16();
        let mut fb = FrameBuffer::new(32, 32).unwrap();
        let floor = Color {
            r: 220,
            g: 215,
            b: 200,
            a: 255,
        };
        fb.fill_rect(16, 16, 16, 16, floor).unwrap();
        SoftbufferRenderer::draw_atmos_overlay(&snapshot, &camera, &mut fb).unwrap();
        // 20 °C → green #5CBF4E. Floor blended with green at alpha 110.
        // tint_rect uses integer rounding (+127 before /255): r 164.2→165,
        // g 204.4→205, b 147.9→147; within ±1 of blend_rect truncation
        // (164, 204, 147).
        let expected = Color {
            r: 165,
            g: 205,
            b: 147,
            a: 255,
        };
        assert_eq!(
            fb.pixel(24, 24),
            Some(expected),
            "floor tile centre tinted green for temperature overlay"
        );
    }
}
