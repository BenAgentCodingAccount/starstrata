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
use super::frame::{draw_frame_cpu, RenderAssets};
#[cfg(feature = "graphics")]
use super::GraphicsRenderer;
#[cfg(feature = "graphics")]
use crate::render::graphics::camera::Camera;
#[cfg(feature = "graphics")]
use crate::render::graphics::limits::{MAX_FRAMEBUFFER_BYTES, MAX_FRAMEBUFFER_DIMENSION};
use crate::render::graphics::sprite_renderer::SpriteRenderer;
#[cfg(feature = "graphics")]
use crate::render::graphics::tilemap_renderer::TilemapRenderer;
#[cfg(feature = "graphics")]
use crate::render::graphics_errors::GraphicsError;
#[cfg(feature = "graphics")]
use crate::render::snapshot::RenderSnapshot;
#[cfg(feature = "graphics")]
use crate::render::{FrameBuffer, RenderTarget};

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
    /// Tile and entity sprites, font and site overlay.
    assets: RenderAssets,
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
        Self::new_shared(std::sync::Arc::new(window), width, height)
    }

    /// Like [`Self::new`], for a window that is already shared (for example
    /// after the GPU renderer failed to start on it).
    pub fn new_shared(
        window: std::sync::Arc<winit::window::Window>,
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
            assets: RenderAssets::new(),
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
        draw_frame_cpu(
            &mut self.assets,
            snapshot,
            &self.camera,
            &mut self.framebuffer,
        )?;
        self.present()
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
        &mut self.assets.tilemap
    }

    /// Returns a mutable reference to the sprite renderer for sprite registration.
    pub fn sprite_renderer_mut(&mut self) -> &mut SpriteRenderer {
        &mut self.assets.sprites
    }

    /// Loads the optional `tiles/site.png` overlay sprite.
    ///
    /// A missing file leaves `site_overlay` as `None` with no warning: sites
    /// then draw a `#F1C40F` outline instead.
    pub fn load_site_overlay(&mut self, path: &Path) {
        self.assets.load_site_overlay(path);
    }

    /// Loads a font from bytes and installs it as the debug-text renderer.
    ///
    /// Replaces any previously installed font. Font parsing is wrapped in
    /// `panic::catch_unwind` so malformed fonts map to [`GraphicsError::FontLoad`]
    /// rather than aborting.
    pub fn load_font(&mut self, font_bytes: &[u8]) -> Result<(), GraphicsError> {
        self.assets.load_font(font_bytes)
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

    fn assets_mut(&mut self) -> &mut RenderAssets {
        &mut self.assets
    }

    fn assets(&self) -> &RenderAssets {
        &self.assets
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
