// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Atlas layout: where each image sits in the GPU atlas texture array.
//!
//! Pure bookkeeping, no GPU: one shelf packer per page (a layer of the
//! texture array), up to [`MAX_ATLAS_COUNT`] pages, plus padded pixel
//! blocks ready for upload. An image goes on the first page with room; a
//! new page opens when none has any. Every image gets a 2-pixel border so filtered sampling at a
//! quad's edge, even on a turned grid, never reads a neighbouring image:
//! - sprites repeat their edge pixels into the border, so a tile edge keeps
//!   its colour;
//! - glyphs get a transparent border.

use crate::game::fast_hash::FastMap;

use super::batch::ImageKey;
use crate::render::graphics::limits::{MAX_ATLAS_COUNT, MAX_ATLAS_DIMENSION};

/// Atlas page side length in pixels.
pub const ATLAS_SIZE: u32 = MAX_ATLAS_DIMENSION;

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

/// A block of RGBA pixels to copy into the atlas at `(x, y)` of `page`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Upload {
    /// The page (texture array layer).
    pub page: u32,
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

/// Where one image sits: its page and its normalized texture coordinates
/// `[u0, v0, u1, v1]` on that page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AtlasSpot {
    /// The page (texture array layer).
    pub page: u32,
    /// `[u0, v0, u1, v1]`.
    pub uv: [f32; 4],
}

/// Where each image sits.
#[derive(Debug, Clone)]
pub struct AtlasLayout {
    pages: Vec<ShelfPacker>,
    spots: FastMap<ImageKey, AtlasSpot>,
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
            pages: vec![ShelfPacker::new(ATLAS_SIZE)],
            spots: FastMap::default(),
        }
    }

    /// Where an image sits, or `None` when it is not in the atlas.
    pub fn spot(&self, key: ImageKey) -> Option<AtlasSpot> {
        self.spots.get(&key).copied()
    }

    /// Whether an image is in the atlas.
    pub fn contains(&self, key: ImageKey) -> bool {
        self.spots.contains_key(&key)
    }

    /// How many pages are open (at least one).
    pub fn page_count(&self) -> u32 {
        self.pages.len() as u32
    }

    /// Reserve a `w` x `h` block on the first page with room, opening a
    /// page when none has any. `None` when every page is full and no more
    /// may open.
    fn alloc(&mut self, w: u32, h: u32) -> Option<(u32, u32, u32)> {
        for (page, packer) in self.pages.iter_mut().enumerate() {
            if let Some((x, y)) = packer.alloc(w, h) {
                return Some((page as u32, x, y));
            }
        }
        if self.pages.len() >= MAX_ATLAS_COUNT {
            return None;
        }
        let mut packer = ShelfPacker::new(ATLAS_SIZE);
        let (x, y) = packer.alloc(w, h)?;
        self.pages.push(packer);
        Some((self.pages.len() as u32 - 1, x, y))
    }

    /// Add an RGBA image (`w * h * 4` bytes). Edge pixels are repeated into
    /// the border. Returns the block to upload, or `None` when every page
    /// is full.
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
        let (page, x, y) = self.alloc(bw, bh)?;
        let mut rgba = Vec::with_capacity((bw * bh * 4) as usize);
        for row in 0..bh as i32 {
            for col in 0..bw as i32 {
                rgba.extend_from_slice(&pixel(col - PAD as i32, row - PAD as i32));
            }
        }
        let s = ATLAS_SIZE as f32;
        let uv = [
            (x + PAD) as f32 / s,
            (y + PAD) as f32 / s,
            (x + PAD + w) as f32 / s,
            (y + PAD + h) as f32 / s,
        ];
        self.spots.insert(key, AtlasSpot { page, uv });
        Some(Upload {
            page,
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
        let spot = atlas.spot(ImageKey::Tile(0, Heading::S)).unwrap();
        let s = ATLAS_SIZE as f32;
        assert_eq!(spot.uv, [2.0 / s, 2.0 / s, 4.0 / s, 3.0 / s]);
        assert_eq!((spot.page, up.page), (0, 0));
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
    fn a_full_page_opens_the_next_up_to_the_cap() {
        let mut atlas = AtlasLayout::new();
        // A block as big as a page (with its border), one per page.
        let side = ATLAS_SIZE - 2 * PAD;
        let cov = vec![0u8; (side * side) as usize];
        for page in 0..MAX_ATLAS_COUNT as u32 {
            let up = atlas
                .add_coverage(ImageKey::Glyph(page.into()), side, side, &cov)
                .expect("a new page opens");
            assert_eq!(up.page, page);
            assert_eq!(atlas.spot(ImageKey::Glyph(page.into())).unwrap().page, page);
        }
        assert_eq!(atlas.page_count(), MAX_ATLAS_COUNT as u32);
        assert!(atlas
            .add_coverage(ImageKey::Glyph(99), 1, 1, &[0])
            .is_none());
    }

    #[test]
    fn small_images_fill_an_earlier_page_first() {
        let mut atlas = AtlasLayout::new();
        let side = ATLAS_SIZE - 2 * PAD;
        let cov = vec![0u8; (side * (side - 100)) as usize];
        // Most of page 0, leaving a strip at the bottom.
        atlas.add_coverage(ImageKey::Glyph(1), side, side - 100, &cov);
        let big = vec![0u8; (side * 200) as usize];
        assert_eq!(
            atlas
                .add_coverage(ImageKey::Glyph(2), side, 200, &big)
                .unwrap()
                .page,
            1
        );
        // A small one still fits in page 0's strip.
        assert_eq!(
            atlas
                .add_coverage(ImageKey::Glyph(3), 8, 8, &[0; 64])
                .unwrap()
                .page,
            0
        );
    }

    /// Every PNG under `assets/sprites/`, recursively.
    fn every_sprite_file(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                every_sprite_file(&path, out);
            } else if path.extension().is_some_and(|e| e == "png") {
                out.push(path);
            }
        }
    }

    #[test]
    fn every_sprite_file_and_a_full_glyph_set_fit_with_room_to_spare() {
        use crate::render::graphics::sprite_loader::SpriteLoader;
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/sprites");
        let mut files = Vec::new();
        every_sprite_file(&dir, &mut files);
        files.sort();
        assert!(files.len() > 100, "the whole sprite set: {}", files.len());
        let mut atlas = AtlasLayout::new();
        // Every file, each at four headings' worth of keys, so it is
        // counted as often as the most a kind could load.
        let mut key = 0u64;
        for file in &files {
            let s = SpriteLoader::load_sprite(file).unwrap();
            for _ in 0..4 {
                key += 1;
                let up = atlas.add_rgba(ImageKey::Glyph(key), s.width(), s.height(), s.as_bytes());
                assert!(up.is_some(), "{} did not fit", file.display());
            }
        }
        // Printable ASCII at every size the UI might use, as square blocks
        // as big as the size (larger than real glyphs).
        for size in [10u32, 12, 14, 16, 18, 20, 24, 28, 32, 40, 48, 64] {
            let cov = vec![255u8; (size * size) as usize];
            for _ in ' '..='~' {
                key += 1;
                let up = atlas.add_coverage(ImageKey::Glyph(key), size, size, &cov);
                assert!(up.is_some(), "glyph {key} at {size} px did not fit");
            }
        }
        assert!(
            atlas.page_count() < MAX_ATLAS_COUNT as u32,
            "pages to spare: {} of {MAX_ATLAS_COUNT}",
            atlas.page_count()
        );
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
