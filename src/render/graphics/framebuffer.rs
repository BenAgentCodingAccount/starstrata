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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_creates_zeroed_buffer() {
        let fb = FrameBuffer::new(4, 2).unwrap();
        assert_eq!(fb.width(), 4);
        assert_eq!(fb.height(), 2);
        assert_eq!(fb.stride(), 16);
        assert_eq!(fb.as_bytes().len(), 32);
        assert!(fb.as_bytes().iter().all(|&b| b == 0));
    }

    #[test]
    fn new_rejects_zero_dimensions() {
        assert!(FrameBuffer::new(0, 10).is_err());
        assert!(FrameBuffer::new(10, 0).is_err());
        assert!(FrameBuffer::new(0, 0).is_err());
    }

    #[test]
    fn new_rejects_oversized_dimension() {
        let err = FrameBuffer::new(MAX_FRAMEBUFFER_DIMENSION + 1, 10).unwrap_err();
        assert!(!err.to_string().is_empty());
    }

    #[test]
    fn new_rejects_oversized_bytes() {
        // 2048 x 2048 x 4 == MAX_FRAMEBUFFER_BYTES (allowed).
        let _ = FrameBuffer::new(MAX_FRAMEBUFFER_DIMENSION, MAX_FRAMEBUFFER_DIMENSION).unwrap();
        // One pixel more exceeds the byte cap.
        let err =
            FrameBuffer::new(MAX_FRAMEBUFFER_DIMENSION + 1, MAX_FRAMEBUFFER_DIMENSION).unwrap_err();
        assert!(!err.to_string().is_empty());
    }

    #[test]
    fn fill_rect_and_pixel_readback() {
        let mut fb = FrameBuffer::new(4, 4).unwrap();
        let red = Color {
            r: 255,
            g: 0,
            b: 0,
            a: 255,
        };
        fb.fill_rect(1, 1, 2, 2, red).unwrap();

        assert_eq!(
            fb.pixel(0, 0),
            Some(Color {
                r: 0,
                g: 0,
                b: 0,
                a: 0
            })
        );
        assert_eq!(fb.pixel(1, 1), Some(red));
        assert_eq!(fb.pixel(2, 2), Some(red));
        assert_eq!(
            fb.pixel(3, 3),
            Some(Color {
                r: 0,
                g: 0,
                b: 0,
                a: 0
            })
        );
    }

    #[test]
    fn fill_rect_rejects_out_of_bounds() {
        let mut fb = FrameBuffer::new(4, 4).unwrap();
        let red = Color {
            r: 255,
            g: 0,
            b: 0,
            a: 255,
        };
        // Origin outside the buffer.
        assert!(fb.fill_rect(4, 0, 1, 1, red).is_err());
        assert!(fb.fill_rect(0, 4, 1, 1, red).is_err());
        // Rectangle extending past the right/bottom edge.
        assert!(fb.fill_rect(3, 0, 2, 1, red).is_err());
        assert!(fb.fill_rect(0, 3, 1, 2, red).is_err());
    }

    #[test]
    fn pixel_out_of_bounds_returns_none() {
        let fb = FrameBuffer::new(4, 4).unwrap();
        assert_eq!(fb.pixel(4, 0), None);
        assert_eq!(fb.pixel(0, 4), None);
        assert_eq!(fb.pixel(99, 99), None);
    }

    #[test]
    fn stride_calculation() {
        let fb = FrameBuffer::new(7, 3).unwrap();
        assert_eq!(fb.stride(), 7 * 4);
        assert_eq!(fb.as_bytes().len(), 7 * 3 * 4);
    }
}
