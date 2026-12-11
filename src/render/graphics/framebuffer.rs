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

    /// Tint the axis-aligned rectangle `[x, x+w) x [y, y+h)` with `color`
    /// using integer source-over alpha blending at `alpha` (0..=255).
    ///
    /// Faster than [`blend_rect`](Self::blend_rect): clips once up front,
    /// works on whole rows via [`row_bytes_mut`](Self::row_bytes_mut), and
    /// uses integer maths with no per-pixel bounds checks or floating point.
    ///
    /// The destination alpha is left unchanged. Per pixel:
    ///   `out = (dst * (255 - alpha) + overlay * alpha + 127) / 255`
    /// which rounds to nearest, so results match [`blend_rect`] within ±1 per
    /// channel.
    ///
    /// Clips to the buffer bounds. Never returns an error for out-of-bounds
    /// rectangles; they are simply clipped. A fully off-screen rectangle is a
    /// no-op.
    pub fn tint_rect(&mut self, x: i32, y: i32, w: u32, h: u32, color: Color, alpha: u8) {
        if w == 0 || h == 0 || alpha == 0 {
            return;
        }

        // Clip rectangle to buffer bounds once, up front.
        let x_start = x.max(0) as u32;
        let y_start = y.max(0) as u32;
        let x_end = (x + w as i32).max(0).min(self.width as i32) as u32;
        let y_end = (y + h as i32).max(0).min(self.height as i32) as u32;

        if x_start >= x_end || y_start >= y_end {
            return; // Fully off-screen
        }

        let inv = 255u32 - alpha as u32;
        // Premultiply source channels by alpha once, not per pixel.
        let src_r = color.r as u32 * alpha as u32;
        let src_g = color.g as u32 * alpha as u32;
        let src_b = color.b as u32 * alpha as u32;

        for row in y_start..y_end {
            let row = self.row_bytes_mut(row);
            let col_start = x_start as usize * 4;
            let col_end = x_end as usize * 4;
            for col in (col_start..col_end).step_by(4) {
                let base = col;
                let dst_r = row[base] as u32;
                let dst_g = row[base + 1] as u32;
                let dst_b = row[base + 2] as u32;

                // Integer alpha blend, rounding to nearest (+127 before /255).
                row[base] = ((dst_r * inv + src_r + 127) / 255) as u8;
                row[base + 1] = ((dst_g * inv + src_g + 127) / 255) as u8;
                row[base + 2] = ((dst_b * inv + src_b + 127) / 255) as u8;
                // row[base + 3] (destination alpha) is left unchanged.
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

    /// Write the pixels into `dst` as `u32` values in `0x00RRGGBB` format,
    /// softbuffer's pixel format (alpha is dropped), with no buffer in
    /// between. Returns `false`, writing nothing, when `dst` does not hold
    /// exactly one value per pixel.
    pub fn write_softbuffer_pixels(&self, dst: &mut [u32]) -> bool {
        let src = self.pixels.as_chunks::<4>().0;
        if dst.len() != src.len() {
            return false;
        }
        for (d, c) in dst.iter_mut().zip(src) {
            *d = (c[0] as u32) << 16 | (c[1] as u32) << 8 | (c[2] as u32);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn softbuffer_pixels_pack_rgb_and_need_an_exact_fit() {
        let mut fb = FrameBuffer::new(2, 1).unwrap();
        fb.fill_rect(1, 0, 1, 1, Color::from((0x12, 0x34, 0x56, 0xFF)))
            .unwrap();
        let mut dst = [7u32; 2];
        assert!(fb.write_softbuffer_pixels(&mut dst));
        assert_eq!(dst[1], 0x0012_3456, "alpha dropped");
        let mut short = [7u32; 1];
        assert!(!fb.write_softbuffer_pixels(&mut short));
        assert_eq!(short, [7], "nothing written");
    }

    fn fill_all(fb: &mut FrameBuffer, color: Color) {
        fb.fill_rect(0, 0, fb.width(), fb.height(), color).unwrap();
    }

    #[test]
    fn tint_rect_matches_blend_rect_within_one_channel() {
        // Grey base, blue overlay at alpha 110. tint_rect should be within
        // ±1 per channel of blend_rect (which reads alpha from color.a).
        let base = Color {
            r: 220,
            g: 215,
            b: 200,
            a: 255,
        };
        let overlay = Color {
            r: 46,
            g: 134,
            b: 193,
            a: 110,
        };
        let alpha = 110u8;

        let mut a = FrameBuffer::new(32, 32).unwrap();
        fill_all(&mut a, base);
        a.blend_rect(8, 8, 16, 16, overlay);

        let mut b = FrameBuffer::new(32, 32).unwrap();
        fill_all(&mut b, base);
        b.tint_rect(8, 8, 16, 16, overlay, alpha);

        for y in 8..24 {
            for x in 8..24 {
                let pa = a.pixel(x, y).unwrap();
                let pb = b.pixel(x, y).unwrap();
                assert!(
                    (pa.r as i32 - pb.r as i32).abs() <= 1,
                    "r mismatch at ({x},{y}): blend={} tint={}",
                    pa.r,
                    pb.r
                );
                assert!(
                    (pa.g as i32 - pb.g as i32).abs() <= 1,
                    "g mismatch at ({x},{y}): blend={} tint={}",
                    pa.g,
                    pb.g
                );
                assert!(
                    (pa.b as i32 - pb.b as i32).abs() <= 1,
                    "b mismatch at ({x},{y}): blend={} tint={}",
                    pa.b,
                    pb.b
                );
                assert_eq!(pa.a, pb.a, "alpha unchanged at ({x},{y})");
                assert_eq!(pb.a, 255, "tint alpha stays 255 at ({x},{y})");
            }
        }
    }

    #[test]
    fn tint_rect_matches_blend_rect_various_alphas() {
        let base = Color {
            r: 100,
            g: 150,
            b: 200,
            a: 255,
        };

        for alpha in [1u8, 64u8, 128u8, 200u8, 255u8] {
            let overlay = Color {
                r: 200,
                g: 50,
                b: 30,
                a: alpha,
            };
            let mut a = FrameBuffer::new(16, 16).unwrap();
            fill_all(&mut a, base);
            a.blend_rect(2, 2, 12, 12, overlay);

            let mut b = FrameBuffer::new(16, 16).unwrap();
            fill_all(&mut b, base);
            b.tint_rect(2, 2, 12, 12, overlay, alpha);

            for y in 2..14 {
                for x in 2..14 {
                    let pa = a.pixel(x, y).unwrap();
                    let pb = b.pixel(x, y).unwrap();
                    assert!(
                        (pa.r as i32 - pb.r as i32).abs() <= 1,
                        "alpha {alpha}: r mismatch at ({x},{y}): blend={} tint={}",
                        pa.r,
                        pb.r
                    );
                    assert!(
                        (pa.g as i32 - pb.g as i32).abs() <= 1,
                        "alpha {alpha}: g mismatch at ({x},{y}): blend={} tint={}",
                        pa.g,
                        pb.g
                    );
                    assert!(
                        (pa.b as i32 - pb.b as i32).abs() <= 1,
                        "alpha {alpha}: b mismatch at ({x},{y}): blend={} tint={}",
                        pa.b,
                        pb.b
                    );
                    assert_eq!(pb.a, 255);
                }
            }
        }
    }

    #[test]
    fn tint_rect_clipped_at_edges() {
        let base = Color {
            r: 200,
            g: 200,
            b: 200,
            a: 255,
        };
        let overlay = Color {
            r: 255,
            g: 0,
            b: 0,
            a: 200,
        };

        // Rect partly off the top-left corner: clipped at left and top edges.
        let mut a = FrameBuffer::new(16, 16).unwrap();
        fill_all(&mut a, base);
        a.blend_rect(-4, -4, 10, 10, overlay);

        let mut b = FrameBuffer::new(16, 16).unwrap();
        fill_all(&mut b, base);
        b.tint_rect(-4, -4, 10, 10, overlay, 200);

        for y in 0..6 {
            for x in 0..6 {
                let pa = a.pixel(x, y).unwrap();
                let pb = b.pixel(x, y).unwrap();
                assert!(
                    (pa.r as i32 - pb.r as i32).abs() <= 1,
                    "edge clip r mismatch at ({x},{y})"
                );
                assert!(
                    (pa.g as i32 - pb.g as i32).abs() <= 1,
                    "edge clip g mismatch at ({x},{y})"
                );
                assert!(
                    (pa.b as i32 - pb.b as i32).abs() <= 1,
                    "edge clip b mismatch at ({x},{y})"
                );
            }
        }
        // Pixels outside the clipped rect stay the base colour.
        assert_eq!(b.pixel(6, 6), Some(base));
    }

    #[test]
    fn tint_rect_zero_alpha_no_change() {
        let base = Color {
            r: 100,
            g: 100,
            b: 100,
            a: 255,
        };
        let overlay = Color {
            r: 255,
            g: 0,
            b: 0,
            a: 255,
        };
        let mut fb = FrameBuffer::new(8, 8).unwrap();
        fill_all(&mut fb, base);
        fb.tint_rect(0, 0, 8, 8, overlay, 0);
        for y in 0..8 {
            for x in 0..8 {
                assert_eq!(fb.pixel(x, y), Some(base));
            }
        }
    }

    #[test]
    fn tint_rect_fully_offscreen_no_change() {
        let base = Color {
            r: 10,
            g: 20,
            b: 30,
            a: 255,
        };
        let mut fb = FrameBuffer::new(8, 8).unwrap();
        fill_all(&mut fb, base);
        fb.tint_rect(
            100,
            100,
            8,
            8,
            Color {
                r: 255,
                g: 0,
                b: 0,
                a: 255,
            },
            255,
        );
        for y in 0..8 {
            for x in 0..8 {
                assert_eq!(fb.pixel(x, y), Some(base));
            }
        }
    }

    #[test]
    fn tint_rect_destination_alpha_unchanged() {
        let base = Color {
            r: 100,
            g: 100,
            b: 100,
            a: 128,
        };
        let overlay = Color {
            r: 255,
            g: 0,
            b: 0,
            a: 255,
        };
        let mut fb = FrameBuffer::new(8, 8).unwrap();
        fill_all(&mut fb, base);
        fb.tint_rect(0, 0, 8, 8, overlay, 200);
        for y in 0..8 {
            for x in 0..8 {
                let p = fb.pixel(x, y).unwrap();
                assert_eq!(p.a, 128, "destination alpha unchanged at ({x},{y})");
            }
        }
    }
}
