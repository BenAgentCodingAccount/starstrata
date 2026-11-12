// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Pure CPU pixel buffer (FrameBuffer core).
//!
//! Headless-testable: no winit, softbuffer, or other windowing/graphics crate
//! dependencies. RGBA8 pixel storage only.
//!
//! Gated behind `#[cfg(feature = "graphics")]`.

use crate::render::graphics::limits::{MAX_FRAMEBUFFER_BYTES, MAX_FRAMEBUFFER_DIMENSION};
use crate::render::graphics_errors::GraphicsError;

/// A single RGBA8 pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl From<(u8, u8, u8, u8)> for Color {
    /// Converts a `(r, g, b, a)` tuple into a [`Color`], eliminating the
    /// snapshot/graphics type confusion at the render seam.
    fn from(val: (u8, u8, u8, u8)) -> Self {
        Color {
            r: val.0,
            g: val.1,
            b: val.2,
            a: val.3,
        }
    }
}

/// A CPU-owned RGBA8 pixel buffer.
///
/// Pixels are stored row-major as `[r, g, b, a, r, g, b, a, ...]`. Row stride
/// is `width * 4` bytes. Allocation size is `width * height * 4` bytes and is
/// validated against [`MAX_FRAMEBUFFER_BYTES`].
#[derive(Debug)]
pub struct FrameBuffer {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl FrameBuffer {
    /// Create a new `width` x `height` framebuffer filled with transparent
    /// black (`0, 0, 0, 0`).
    ///
    /// Rejects when:
    /// - either dimension is zero ([`GraphicsError::SizeZero`])
    /// - either dimension exceeds [`MAX_FRAMEBUFFER_DIMENSION`]
    /// - `width * height * 4` bytes exceeds [`MAX_FRAMEBUFFER_BYTES`]
    pub fn new(width: u32, height: u32) -> Result<Self, GraphicsError> {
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

        Ok(FrameBuffer {
            width,
            height,
            pixels: vec![0u8; bytes],
        })
    }

    /// Returns the buffer width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Returns the buffer height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Returns the row stride in bytes (`width * 4` for RGBA8).
    pub fn stride(&self) -> usize {
        (self.width as usize) * 4
    }

    /// Fill the axis-aligned rectangle `[x, x+w) x [y, y+h)` with `color`.
    ///
    /// Rejects when any part of the rectangle lies outside the buffer
    /// ([`GraphicsError::InvalidFormat`]).
    pub fn fill_rect(
        &mut self,
        x: u32,
        y: u32,
        w: u32,
        h: u32,
        color: Color,
    ) -> Result<(), GraphicsError> {
        if w == 0 || h == 0 {
            return Ok(());
        }
        if x >= self.width || y >= self.height {
            return Err(GraphicsError::InvalidFormat {
                format: "fill_rect origin out of bounds",
            });
        }
        let end_x = x
            .checked_add(w)
            .ok_or_else(|| GraphicsError::InvalidFormat {
                format: "fill_rect width overflow",
            })?;
        let end_y = y
            .checked_add(h)
            .ok_or_else(|| GraphicsError::InvalidFormat {
                format: "fill_rect height overflow",
            })?;
        if end_x > self.width || end_y > self.height {
            return Err(GraphicsError::InvalidFormat {
                format: "fill_rect extends past buffer bounds",
            });
        }

        let bytes_per_pixel = 4u32;
        let [r, g, b, a] = [color.r, color.g, color.b, color.a];

        for row in y..end_y {
            let row_offset = (row as usize) * self.stride();
            let col_start = x as usize * bytes_per_pixel as usize;
            let col_end = end_x as usize * bytes_per_pixel as usize;
            for col in (col_start..col_end).step_by(bytes_per_pixel as usize) {
                let base = row_offset + col;
                self.pixels[base] = r;
                self.pixels[base + 1] = g;
                self.pixels[base + 2] = b;
                self.pixels[base + 3] = a;
            }
        }

        Ok(())
    }

    /// Blend the axis-aligned rectangle `[x, x+w) x [y, y+h)` with `color`
    /// using source-over alpha blending.
    ///
    /// Clips to the buffer bounds. Never returns an error for out-of-bounds
    /// rectangles; they are simply clipped. A fully off-screen rectangle is a no-op.
    pub fn blend_rect(&mut self, x: i32, y: i32, w: u32, h: u32, color: Color) {
        if w == 0 || h == 0 {
            return;
        }

        // Clip rectangle to buffer bounds
        let x_start = x.max(0) as u32;
        let y_start = y.max(0) as u32;
        // Clamp to 0 before casting to u32 to avoid wrap-around with negative values
        let x_end = (x + w as i32).max(0).min(self.width as i32) as u32;
        let y_end = (y + h as i32).max(0).min(self.height as i32) as u32;

        if x_start >= x_end || y_start >= y_end {
            return; // Fully off-screen
        }

        let src_r = color.r as f32;
        let src_g = color.g as f32;
        let src_b = color.b as f32;
        let src_a = color.a as f32 / 255.0;
        let inv_src_a = 1.0 - src_a;

        for row in y_start..y_end {
            let row_offset = (row as usize) * self.stride();
            for col in x_start..x_end {
                let base = row_offset + (col as usize) * 4;
                let dst_r = self.pixels[base] as f32;
                let dst_g = self.pixels[base + 1] as f32;
                let dst_b = self.pixels[base + 2] as f32;
                let dst_a = self.pixels[base + 3] as f32 / 255.0;

                // Standard source-over alpha blending
                let out_a = src_a + dst_a * inv_src_a;
                // Avoid division by zero when out_a is 0 (both fully transparent)
                if out_a == 0.0 {
                    self.pixels[base] = 0;
                    self.pixels[base + 1] = 0;
                    self.pixels[base + 2] = 0;
                    self.pixels[base + 3] = 0;
                } else {
                    let out_r = (src_r * src_a + dst_r * dst_a * inv_src_a) / out_a;
                    let out_g = (src_g * src_a + dst_g * dst_a * inv_src_a) / out_a;
                    let out_b = (src_b * src_a + dst_b * dst_a * inv_src_a) / out_a;

                    self.pixels[base] = out_r as u8;
                    self.pixels[base + 1] = out_g as u8;
                    self.pixels[base + 2] = out_b as u8;
                    self.pixels[base + 3] = (out_a * 255.0) as u8;
                }
            }
        }
    }

    /// Returns the color at pixel `(x, y)`, or `None` if out of bounds.
    pub fn pixel(&self, x: u32, y: u32) -> Option<Color> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let base = (y as usize) * self.stride() + (x as usize) * 4;
        Some(Color {
            r: self.pixels[base],
            g: self.pixels[base + 1],
            b: self.pixels[base + 2],
            a: self.pixels[base + 3],
        })
    }

    /// Writes `color` to pixel `(x, y)`. Returns an error if out of bounds.
    pub fn put_pixel(&mut self, x: u32, y: u32, color: Color) -> Result<(), GraphicsError> {
        if x >= self.width || y >= self.height {
            return Err(GraphicsError::InvalidFormat {
                format: "put_pixel out of bounds",
            });
        }
        let base = (y as usize) * self.stride() + (x as usize) * 4;
        self.pixels[base] = color.r;
        self.pixels[base + 1] = color.g;
        self.pixels[base + 2] = color.b;
        self.pixels[base + 3] = color.a;
        Ok(())
    }

    /// Returns the raw RGBA8 pixel bytes (`&[u8]`), row-major.
    pub fn as_bytes(&self) -> &[u8] {
        &self.pixels
    }

    /// Returns a mutable reference to the RGBA8 bytes of row `row`.
    ///
    /// Panics if `row` is out of bounds. Callers must clip the destination
    /// rectangle to the framebuffer before calling, so every row touched is
    /// guaranteed in bounds.
    pub fn row_bytes_mut(&mut self, row: u32) -> &mut [u8] {
        let width = self.width as usize;
        let row_offset = (row as usize) * width * 4;
        let stride = width * 4;
        &mut self.pixels[row_offset..row_offset + stride]
    }

    /// Returns the pixels as `u32` values in `0x00RRGGBB` format, suitable for
    /// `softbuffer::Buffer`.
    ///
    /// Each `u32` packs one pixel as `0x00RRGGBB` (alpha is dropped, matching
    /// softbuffer's pixel format). Panics if the buffer length is not a
    /// multiple of 4 (should not happen given RGBA8 storage).
    pub fn as_softbuffer_pixels(&self) -> Vec<u32> {
        self.pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| (c[0] as u32) << 16 | (c[1] as u32) << 8 | (c[2] as u32))
            .collect()
    }
}
