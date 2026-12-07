// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Atlas layout: where each image sits in the GPU atlas texture.
//!
//! Pure bookkeeping, no GPU: a shelf packer plus padded pixel blocks ready
//! for upload. Every image gets a 2-pixel border so filtered sampling at a
//! quad's edge, even on a turned grid, never reads a neighbouring image:
//! - sprites repeat their edge pixels into the border, so a tile edge keeps
//!   its colour;
//! - glyphs get a transparent border.

use std::collections::HashMap;

use super::batch::ImageKey;

/// Atlas texture side length in pixels.
pub const ATLAS_SIZE: u32 = 2048;

/// Border round each image, in pixels.
const PAD: u32 = 2;

/// Shelf packer: images fill rows left to right; a new row starts below
/// the tallest image of the last row.
#[derive(Debug, Clone)]
pub struct ShelfPacker {
    size: u32,
    x: u32,
    y: u32,
    shelf_h: u32,
}

impl ShelfPacker {
    /// An empty `size` x `size` packer.
    pub fn new(size: u32) -> Self {
        ShelfPacker {
            size,
            x: 0,
            y: 0,
            shelf_h: 0,
        }
    }

    /// Reserve a `w` x `h` block; returns its top-left, or `None` when full.
    pub fn alloc(&mut self, w: u32, h: u32) -> Option<(u32, u32)> {
        if w > self.size || h > self.size {
            return None;
        }
        if self.x + w > self.size {
            self.y += self.shelf_h;
            self.x = 0;
            self.shelf_h = 0;
        }
        if self.y + h > self.size {
            return None;
        }
        let at = (self.x, self.y);
        self.x += w;
        self.shelf_h = self.shelf_h.max(h);
        Some(at)
    }
}

/// A block of RGBA pixels to copy into the atlas at `(x, y)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Upload {
    /// Left edge in the atlas.
    pub x: u32,
    /// Top edge in the atlas.
    pub y: u32,
    /// Block width (image width plus the border).
    pub w: u32,
    /// Block height.
    pub h: u32,
    /// `w * h * 4` RGBA bytes.
    pub rgba: Vec<u8>,
}

/// Where each image sits, as normalized texture coordinates.
#[derive(Debug, Clone)]
pub struct AtlasLayout {
    packer: ShelfPacker,
    uv: HashMap<ImageKey, [f32; 4]>,
}

impl Default for AtlasLayout {
    fn default() -> Self {
        Self::new()
    }
}

impl AtlasLayout {
    /// An empty atlas.
    pub fn new() -> Self {
        AtlasLayout {
            packer: ShelfPacker::new(ATLAS_SIZE),
            uv: HashMap::new(),
        }
    }

    /// `[u0, v0, u1, v1]` of an image, or `None` when it is not in the atlas.
    pub fn uv(&self, key: ImageKey) -> Option<[f32; 4]> {
        self.uv.get(&key).copied()
    }

    /// Whether an image is in the atlas.
    pub fn contains(&self, key: ImageKey) -> bool {
        self.uv.contains_key(&key)
    }

    /// Add an RGBA image (`w * h * 4` bytes). Edge pixels are repeated into
    /// the border. Returns the block to upload, or `None` when the atlas is
    /// full.
    pub fn add_rgba(&mut self, key: ImageKey, w: u32, h: u32, rgba: &[u8]) -> Option<Upload> {
        self.add_with(key, w, h, |col, row| {
            // Clamp the border to the nearest edge pixel.
            let c = col.clamp(0, w as i32 - 1) as usize;
            let r = row.clamp(0, h as i32 - 1) as usize;
            let i = (r * w as usize + c) * 4;
            [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
        })
    }

    /// Add a glyph coverage bitmap (`w * h` bytes) as white with the
    /// coverage as alpha, with a transparent border.
    pub fn add_coverage(
        &mut self,
        key: ImageKey,
        w: u32,
        h: u32,
        coverage: &[u8],
    ) -> Option<Upload> {
        self.add_with(key, w, h, |col, row| {
            if col < 0 || row < 0 || col >= w as i32 || row >= h as i32 {
                [255, 255, 255, 0]
            } else {
                [
                    255,
                    255,
                    255,
                    coverage[row as usize * w as usize + col as usize],
                ]
            }
        })
    }

    fn add_with(
        &mut self,
        key: ImageKey,
        w: u32,
        h: u32,
        pixel: impl Fn(i32, i32) -> [u8; 4],
    ) -> Option<Upload> {
        if w == 0 || h == 0 {
            return None;
        }
        let (bw, bh) = (w + 2 * PAD, h + 2 * PAD);
        let (x, y) = self.packer.alloc(bw, bh)?;
        let mut rgba = Vec::with_capacity((bw * bh * 4) as usize);
        for row in 0..bh as i32 {
            for col in 0..bw as i32 {
                rgba.extend_from_slice(&pixel(col - PAD as i32, row - PAD as i32));
            }
        }
        let s = ATLAS_SIZE as f32;
        self.uv.insert(
            key,
            [
                (x + PAD) as f32 / s,
                (y + PAD) as f32 / s,
                (x + PAD + w) as f32 / s,
                (y + PAD + h) as f32 / s,
            ],
        );
        Some(Upload {
            x,
            y,
            w: bw,
            h: bh,
            rgba,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::heading::Heading;

    #[test]
    fn packer_fills_rows_then_wraps() {
        let mut p = ShelfPacker::new(10);
        assert_eq!(p.alloc(4, 3), Some((0, 0)));
        assert_eq!(p.alloc(4, 5), Some((4, 0)));
        // Does not fit beside: next shelf starts below the tallest (5).
        assert_eq!(p.alloc(4, 2), Some((0, 5)));
        assert_eq!(p.alloc(10, 4), None, "no room left below");
    }

    #[test]
    fn sprite_border_repeats_edge_pixels() {
        let mut atlas = AtlasLayout::new();
        // 2x1 image: red, blue.
        let rgba = [255, 0, 0, 255, 0, 0, 255, 255];
        let up = atlas
            .add_rgba(ImageKey::Tile(0, Heading::S), 2, 1, &rgba)
            .unwrap();
        assert_eq!((up.w, up.h), (6, 5));
        let px = |c: usize, r: usize| &up.rgba[(r * 6 + c) * 4..(r * 6 + c) * 4 + 4];
        assert_eq!(px(0, 0), [255, 0, 0, 255], "top-left border copies red");
        assert_eq!(
            px(5, 4),
            [0, 0, 255, 255],
            "bottom-right border copies blue"
        );
        let uv = atlas.uv(ImageKey::Tile(0, Heading::S)).unwrap();
        let s = ATLAS_SIZE as f32;
        assert_eq!(uv, [2.0 / s, 2.0 / s, 4.0 / s, 3.0 / s]);
    }

    #[test]
    fn glyph_border_is_transparent_white() {
        let mut atlas = AtlasLayout::new();
        let up = atlas
            .add_coverage(ImageKey::Glyph(7), 1, 1, &[200])
            .unwrap();
        assert_eq!(&up.rgba[0..4], [255, 255, 255, 0]);
        // 1x1 glyph plus border: a 5x5 block; the glyph is the middle pixel.
        let centre = (2 * 5 + 2) * 4;
        assert_eq!(&up.rgba[centre..centre + 4], [255, 255, 255, 200]);
    }

    #[test]
    fn full_atlas_returns_none() {
        let mut atlas = AtlasLayout::new();
        let big = vec![0u8; (ATLAS_SIZE * 4) as usize];
        // An image as wide as the atlas cannot also fit its border.
        assert!(atlas
            .add_coverage(ImageKey::Glyph(1), ATLAS_SIZE, 1, &big)
            .is_none());
    }
}
