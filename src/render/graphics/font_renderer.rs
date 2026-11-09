// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Font renderer: fontdue-based glyph rasterization into a FrameBuffer.
//!
//! Gated behind `#[cfg(feature = "graphics")]`.

use std::panic;
use std::path::PathBuf;

use crate::render::graphics::framebuffer::{Color, FrameBuffer};
use crate::render::graphics::glyph_cache::GlyphCache;
use crate::render::graphics::limits::*;
use crate::render::graphics_errors::{FontError, GraphicsError};

/// Font renderer owning a `fontdue::Font` and an LRU [`GlyphCache`].
///
/// Glyph bitmaps are cached by `(char, size)` key in [`GlyphCache`]; layout
/// metrics come from `fontdue` directly and are not cached.
#[derive(Debug)]
pub struct FontRenderer {
    font: fontdue::Font,
    cache: GlyphCache,
}

impl FontRenderer {
    /// Create a `FontRenderer` from font bytes.
    ///
    /// Font parsing is wrapped in `panic::catch_unwind` so a malformed font
    /// that panics inside fontdue maps to [`GraphicsError::FontLoad`] rather
    /// than aborting.
    pub fn new(font_bytes: &[u8]) -> Result<Self, GraphicsError> {
        if font_bytes.len() > MAX_FONT_FILE_BYTES {
            return Err(GraphicsError::InvalidFormat {
                format: "font file exceeds MAX_FONT_FILE_BYTES",
            });
        }

        let font = panic::catch_unwind(|| {
            fontdue::Font::from_bytes(font_bytes, fontdue::FontSettings::default())
        })
        .map_err(|_| GraphicsError::FontLoad {
            path: PathBuf::new(),
            source: FontError("font is malformed (panicked during parsing)"),
        })?
        .map_err(|_| GraphicsError::FontLoad {
            path: PathBuf::new(),
            source: FontError("font is malformed"),
        })?;

        Ok(FontRenderer {
            font,
            cache: GlyphCache::new(),
        })
    }

    /// Rasterize `text` starting at pixel `(x, y)` with `size` and `color`,
    /// alpha-blending each glyph pixel into `fb`. Out-of-bounds glyph pixels
    /// are clamped silently. Negative coordinates are allowed (text partially
    /// off-screen is clipped correctly).
    pub fn rasterize_text(
        &mut self,
        text: &str,
        x: i32,
        y: i32,
        size: f32,
        color: Color,
        fb: &mut FrameBuffer,
    ) -> Result<(), GraphicsError> {
        let FontRenderer { font, cache } = self;
        let mut cursor_x: f32 = x as f32;

        for ch in text.chars() {
            let key = ((ch as u64) << 32) | (size.to_bits() as u64);
            let metrics = font.metrics(ch, size);
            let glyph_w = metrics.width as u32;
            let glyph_h = metrics.height as u32;
            let advance = metrics.advance_width;

            if glyph_w == 0 || glyph_h == 0 {
                cursor_x += advance;
                continue;
            }

            if glyph_w > MAX_GLYPH_DIMENSION || glyph_h > MAX_GLYPH_DIMENSION {
                return Err(GraphicsError::InvalidFormat {
                    format: "glyph dimensions exceed MAX_GLYPH_DIMENSION",
                });
            }

            // Cache hit returns stored pixels; cache miss rasterizes once.
            let pixels = cache
                .get_or_rasterize(key, glyph_w, glyph_h, || {
                    let (_m, raster) = font.rasterize(ch, size);
                    Ok(raster)
                })
                .map_err(|_| GraphicsError::InvalidFormat {
                    format: "glyph cache admission failed",
                })?;

            let advance = metrics.advance_width;

            for row in 0..glyph_h {
                let fy = y as f32 + row as f32;
                if fy < 0.0 || fy >= fb.height() as f32 {
                    continue;
                }
                let gy = row as usize * glyph_w as usize;
                for col in 0..glyph_w {
                    let fx = cursor_x + col as f32;
                    if fx < 0.0 || fx >= fb.width() as f32 {
                        continue;
                    }
                    let alpha = pixels[gy + col as usize];
                    if alpha == 0 {
                        continue;
                    }
                    let px = fx as u32;
                    let py = fy as u32;
                    let src_a = alpha as f32 / 255.0;
                    let inv_src_a = 1.0 - src_a;
                    let dst = fb.pixel(px, py).unwrap_or(Color {
                        r: 0,
                        g: 0,
                        b: 0,
                        a: 0,
                    });
                    let blended = Color {
                        r: (color.r as f32 * src_a + dst.r as f32 * inv_src_a) as u8,
                        g: (color.g as f32 * src_a + dst.g as f32 * inv_src_a) as u8,
                        b: (color.b as f32 * src_a + dst.b as f32 * inv_src_a) as u8,
                        a: (dst.a as f32 * inv_src_a + color.a as f32 * src_a) as u8,
                    };
                    fb.put_pixel(px, py, blended)?;
                }
            }

            cursor_x += advance;
        }

        Ok(())
    }

    /// Measure the width and height of `text` at the given `size` without
    /// drawing it.
    pub fn measure_text(&self, text: &str, size: f32) -> (u32, u32) {
        let mut total_width: f32 = 0.0;
        let mut max_height: u32 = 0;

        for ch in text.chars() {
            let metrics = self.font.metrics(ch, size);
            total_width += metrics.advance_width;
            max_height = max_height.max(metrics.height as u32);
        }

        (total_width.ceil() as u32, max_height)
    }

    /// Number of glyphs currently cached (test access).
    #[cfg(test)]
    pub fn cache_len(&self) -> usize {
        self.cache.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_creation_rejects_oversized() {
        let big = vec![0u8; MAX_FONT_FILE_BYTES + 1];
        let err = FontRenderer::new(&big).unwrap_err();
        assert!(!err.to_string().is_empty());
    }
}
