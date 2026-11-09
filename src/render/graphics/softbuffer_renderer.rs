// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Softbuffer renderer: real `softbuffer::Buffer` wrapper.
//!
//! Gated behind `#[cfg(feature = "graphics")]`. Wraps a `winit::window::Window`
//! and presents CPU-rendered frames from a [`crate::render::snapshot::RenderSnapshot`]
//! through a `softbuffer::Surface`/`softbuffer::Buffer`.
//!
//! Notes on the `softbuffer` 0.4.8 API:
//! - `softbuffer::Surface::new` borrows a `softbuffer::Context`, and
//!   `Buffer::present(self)` consumes the buffer, so the surface/buffer cannot
//!   be stored as struct fields alongside the window. They are created per
//!   `present()` call instead.
//! - `softbuffer::GraphicsContext` does not exist in 0.4.8; `softbuffer::Context`
//!   is used instead.
//! - Buffer pixels are `u32` in `0x00RRGGBB` format, so RGBA8 framebuffer pixels
//!   are converted on present.

use std::io;

#[cfg(feature = "graphics")]
use super::ui_draw::draw_ui;
#[cfg(feature = "graphics")]
use super::GraphicsRenderer;
#[cfg(feature = "graphics")]
use crate::render::graphics::camera::Camera;
#[cfg(feature = "graphics")]
use crate::render::graphics::font_renderer::FontRenderer;
#[cfg(feature = "graphics")]
use crate::render::graphics::limits::{MAX_FRAMEBUFFER_BYTES, MAX_FRAMEBUFFER_DIMENSION};
#[cfg(feature = "graphics")]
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
#[derive(Debug)]
#[cfg(feature = "graphics")]
pub struct SoftbufferRenderer {
    window: std::sync::Arc<winit::window::Window>,
    framebuffer: FrameBuffer,
    camera: Camera,
    tilemap_renderer: TilemapRenderer,
    sprite_renderer: SpriteRenderer,
    font_renderer: Option<FontRenderer>,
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

        Ok(Self {
            window: std::sync::Arc::new(window),
            framebuffer,
            camera,
            tilemap_renderer: TilemapRenderer::new(),
            sprite_renderer: SpriteRenderer::new(),
            font_renderer: None,
            width,
            height,
        })
    }

    /// Copy the current framebuffer into a `softbuffer::Buffer` and present it
    /// to the window surface.
    pub fn present(&self) -> Result<(), GraphicsError> {
        let context = softbuffer::Context::new(std::sync::Arc::clone(&self.window))
            .map_err(|source| GraphicsError::BufferCreation { source })?;
        let mut surface = softbuffer::Surface::new(&context, std::sync::Arc::clone(&self.window))
            .map_err(|source| GraphicsError::BufferCreation { source })?;
        let width = std::num::NonZeroU32::new(self.width)
            .ok_or(GraphicsError::SizeZero { dimension: "width" })?;
        let height = std::num::NonZeroU32::new(self.height).ok_or(GraphicsError::SizeZero {
            dimension: "height",
        })?;
        surface
            .resize(width, height)
            .map_err(|source| GraphicsError::BufferCreation { source })?;

        let mut buffer = surface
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

        // Draw entities through the camera-transformed sprite renderer.
        self.sprite_renderer.draw(snapshot, &self.camera, fb)?;

        // Draw UI elements (panels, text, menus).
        if !snapshot.ui.is_empty() {
            if let Some(font_renderer) = &mut self.font_renderer {
                draw_ui(&snapshot.ui, font_renderer, fb)?;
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
                    let y = 10 + (i as u32) * 18;
                    font_renderer.rasterize_text(line, 10, y, 16.0, white, fb)?;
                }
            }
        }

        self.present()
    }

    /// Resize the framebuffer to `width` x `height` pixels.
    ///
    /// Revalidates dimensions before reallocating. Leaves existing state
    /// unchanged if validation fails. The softbuffer surface/buffer are
    /// recreated on the next [`Self::present`] call.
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
        self.camera.set_viewport(width, height);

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

    /// Sets the fixed tile pixel size used by the tilemap renderer.
    ///
    /// Delegates to [`TilemapRenderer::set_tile_size_px`]. When set, tiles are
    /// drawn at this fixed pixel size instead of auto-computing from the
    /// camera zoom.
    pub fn set_tile_size_px(&mut self, px: u32) {
        self.tilemap_renderer_mut().set_tile_size_px(px);
    }

    /// Returns a mutable reference to the sprite renderer for sprite registration.
    pub fn sprite_renderer_mut(&mut self) -> &mut SpriteRenderer {
        &mut self.sprite_renderer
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

    fn resize(&mut self, width: u32, height: u32) {
        let _ = self.resize(width, height);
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

    fn resize(&mut self, width: u32, height: u32) {
        let _ = self.resize(width, height);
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
