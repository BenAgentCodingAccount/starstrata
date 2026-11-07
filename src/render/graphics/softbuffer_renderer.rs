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

#[cfg(feature = "graphics")]
use super::GraphicsRenderer;
#[cfg(feature = "graphics")]
use crate::render::graphics::limits::{MAX_FRAMEBUFFER_BYTES, MAX_FRAMEBUFFER_DIMENSION};
#[cfg(feature = "graphics")]
use crate::render::graphics_errors::GraphicsError;
#[cfg(feature = "graphics")]
use crate::render::snapshot::RenderSnapshot;
#[cfg(feature = "graphics")]
use crate::render::{Color, FrameBuffer};

/// Real softbuffer renderer wrapping `winit` + `softbuffer`.
///
/// Draws tiles (Wall→dark, Floor→light), the player (`@` as a colored rect),
/// and entities into a [`FrameBuffer`], then copies the pixels to a
/// `softbuffer::Buffer` and calls `present()`.
#[derive(Debug)]
#[cfg(feature = "graphics")]
pub struct SoftbufferRenderer {
    window: std::sync::Arc<winit::window::Window>,
    framebuffer: FrameBuffer,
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

        Ok(Self {
            window: std::sync::Arc::new(window),
            framebuffer,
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

        let src = self.framebuffer.as_bytes();
        if buffer.len() != src.len() / 4 {
            return Err(GraphicsError::InvalidFormat {
                format: "softbuffer buffer size does not match framebuffer",
            });
        }
        let (chunks, _) = src.as_chunks::<4>();
        for (dst, chunk) in buffer.iter_mut().zip(chunks) {
            // softbuffer pixel format: 0x00RRGGBB
            *dst = (chunk[0] as u32) << 16 | (chunk[1] as u32) << 8 | (chunk[2] as u32);
        }

        buffer
            .present()
            .map_err(|source| GraphicsError::PresentFailed { source, attempt: 1 })?;
        Ok(())
    }

    /// Draw one frame from `snapshot` into the surface and present it.
    ///
    /// Renders tiles (Wall→dark gray, Floor→light gray), the player (`@` as a
    /// colored rect), and entities into the [`FrameBuffer`], then presents via
    /// [`Self::present`].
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

        // Tile dimensions in pixels: cover the whole framebuffer.
        let tile_w = self.width / snapshot.width.max(1);
        let tile_h = self.height / snapshot.height.max(1);

        let wall = Color {
            r: 80,
            g: 80,
            b: 90,
            a: 255,
        };
        let floor = Color {
            r: 200,
            g: 200,
            b: 200,
            a: 255,
        };

        // Draw tiles row-major.
        for ty in 0..snapshot.height {
            for tx in 0..snapshot.width {
                let idx = (ty as usize) * (snapshot.width as usize) + (tx as usize);
                let kind = snapshot
                    .tiles
                    .get(idx)
                    .copied()
                    .unwrap_or(crate::game::world::TileKind::Floor);
                let color = match kind {
                    crate::game::world::TileKind::Wall => wall,
                    crate::game::world::TileKind::Floor => floor,
                };
                let x = tx * tile_w;
                let y = ty * tile_h;
                // Clamp w/h to stay in bounds on the last row/col.
                let w = if tx == snapshot.width - 1 {
                    self.width - x
                } else {
                    tile_w
                };
                let h = if ty == snapshot.height - 1 {
                    self.height - y
                } else {
                    tile_h
                };
                if w > 0 && h > 0 {
                    fb.fill_rect(x, y, w, h, color)?;
                }
            }
        }

        // Player (@) as a colored rect.
        let player_color = Color {
            r: 255,
            g: 220,
            b: 0,
            a: 255,
        };
        if let Some((px, py)) = snapshot.player_position {
            let x = px * tile_w;
            let y = py * tile_h;
            let w = tile_w.min(self.width - x);
            let h = tile_h.min(self.height - y);
            if w > 0 && h > 0 {
                fb.fill_rect(x, y, w, h, player_color)?;
            }
        }

        // Entities as tinted rects.
        for entity in &snapshot.entities {
            let x = entity.position.0 * tile_w;
            let y = entity.position.1 * tile_h;
            let w = tile_w.min(self.width - x);
            let h = tile_h.min(self.height - y);
            if w > 0 && h > 0 {
                let tint = entity.tint;
                let color = Color {
                    r: tint.0,
                    g: tint.1,
                    b: tint.2,
                    a: tint.3,
                };
                fb.fill_rect(x, y, w, h, color)?;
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
}

#[cfg(feature = "graphics")]
impl GraphicsRenderer for SoftbufferRenderer {
    fn draw(&mut self, snapshot: &RenderSnapshot) {
        let _ = self.draw(snapshot);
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
}
