// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Screen-space drawing surface shared by the CPU and GPU renderers.
//!
//! The UI and text code ([`crate::render::graphics::ui_draw`] and
//! [`crate::render::graphics::font_renderer`]) lays out panels and glyphs
//! once and draws them through this trait. The CPU renderer implements it
//! on [`FrameBuffer`] (pixels are blended at once); the GPU renderer
//! implements it on a quad batch (each call becomes a textured quad).
//! Because both backends run the same layout code, text and panels land on
//! the same pixels in both.

use crate::render::graphics::framebuffer::{Color, FrameBuffer};
use crate::render::graphics::sprite_loader::Sprite;
use crate::render::graphics_errors::GraphicsError;
use crate::render::snapshot::Cell;
use crate::render::ui::shape::Shape;
use crate::render::ui::Rect;

/// A screen-space surface that UI panels and glyphs are drawn onto.
///
/// Coordinates are pixels from the top-left of the surface. Anything
/// outside the surface is clipped by the implementation.
pub trait Canvas {
    /// Surface width in pixels.
    fn canvas_width(&self) -> u32;

    /// Surface height in pixels.
    fn canvas_height(&self) -> u32;

    /// Alpha-blend a solid rectangle (source-over, using `color.a`).
    fn blend_rect(&mut self, x: i32, y: i32, w: u32, h: u32, color: Color);

    /// How much larger than their size glyphs are drawn, to stay sharp on a
    /// screen with that many pixels to one of the surface's.
    fn glyph_scale(&self) -> f32 {
        1.0
    }

    /// Whether [`Self::draw_glyph`] needs the bitmap of `key`: a backend
    /// that has it already takes an empty `coverage`, which saves making it.
    fn wants_coverage(&self, key: u64) -> bool {
        let _ = key;
        true
    }

    /// Draw one glyph bitmap with its top-left at `(left, top)`: like the
    /// bitmap, in pixels [`Self::glyph_scale`] to each of the surface's.
    ///
    /// `coverage` is `w * h` bytes, row-major, one coverage value (0-255)
    /// per pixel (or empty, see [`Self::wants_coverage`]). `key` identifies the bitmap (character and size) so a
    /// backend can cache it; equal keys always carry equal bitmaps.
    #[allow(clippy::too_many_arguments)]
    fn draw_glyph(
        &mut self,
        key: u64,
        left: i32,
        top: i32,
        w: u32,
        h: u32,
        coverage: &[u8],
        color: Color,
    ) -> Result<(), GraphicsError>;

    /// Draw one of the UI's shapes; by default pixel by pixel.
    fn draw_shape(&mut self, shape: &Shape) {
        crate::render::graphics::shape_pixels::draw_shape(shape, self);
    }

    /// Draw `cell` of the picture `image` scaled (nearest) all over `rect`,
    /// its colours multiplied by `tint`. By default its opaque pixels are
    /// blended as rectangles; a backend that keeps the pictures itself
    /// draws the cell of its own instead.
    fn draw_picture(&mut self, cell: Cell, image: Option<&Sprite>, rect: Rect, tint: (u8, u8, u8)) {
        let Some(image) = image else { return };
        let times = |a: u8, b: u8| (u16::from(a) * u16::from(b) / 255) as u8;
        let w = image.width() / u32::from(cell.of.0.max(1));
        let h = image.height() / u32::from(cell.of.1.max(1));
        if w == 0 || h == 0 {
            return;
        }
        let (left, top) = (w * u32::from(cell.at.0), h * u32::from(cell.at.1));
        let px = image.as_bytes();
        for dy in 0..rect.h {
            let sy = top + dy * h / rect.h;
            for dx in 0..rect.w {
                let sx = left + dx * w / rect.w;
                let o = ((sy * image.width() + sx) * 4) as usize;
                if px[o + 3] == 0 {
                    continue;
                }
                let color = Color {
                    r: times(px[o], tint.0),
                    g: times(px[o + 1], tint.1),
                    b: times(px[o + 2], tint.2),
                    a: px[o + 3],
                };
                self.blend_rect(rect.x + dx as i32, rect.y + dy as i32, 1, 1, color);
            }
        }
    }
}

impl Canvas for FrameBuffer {
    fn canvas_width(&self) -> u32 {
        self.width()
    }

    fn canvas_height(&self) -> u32 {
        self.height()
    }

    fn blend_rect(&mut self, x: i32, y: i32, w: u32, h: u32, color: Color) {
        FrameBuffer::blend_rect(self, x, y, w, h, color);
    }

    fn draw_glyph(
        &mut self,
        _key: u64,
        left: i32,
        top: i32,
        w: u32,
        h: u32,
        coverage: &[u8],
        color: Color,
    ) -> Result<(), GraphicsError> {
        let fb_w = self.width() as i32;
        let fb_h = self.height() as i32;
        for row in 0..h {
            let py = top + row as i32;
            if py < 0 || py >= fb_h {
                continue;
            }
            let gy = row as usize * w as usize;
            for col in 0..w {
                let px = left + col as i32;
                if px < 0 || px >= fb_w {
                    continue;
                }
                let alpha = coverage[gy + col as usize];
                if alpha == 0 {
                    continue;
                }
                let (px, py) = (px as u32, py as u32);
                let src_a = alpha as f32 / 255.0;
                let inv_src_a = 1.0 - src_a;
                let dst = self.pixel(px, py).unwrap_or(Color {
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
                self.put_pixel(px, py, blended)?;
            }
        }
        Ok(())
    }
}
