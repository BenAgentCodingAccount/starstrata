// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Atlas layout: where each image sits in the GPU atlas texture array.
//!
//! Pure bookkeeping, no GPU: one shelf packer per page (a layer of the
//! texture array), up to [`MAX_ATLAS_COUNT`] pages, plus padded pixel
//! blocks ready for upload. An image goes on the first page with room; a
//! new page opens when none has any. Every image gets a border ([`PAD`]) so filtered sampling at a
//! quad's edge, even on a turned grid, never reads a neighbouring image:
//! - sprites repeat their edge pixels into the border, so a tile edge keeps
//!   its colour;
//! - glyphs get a transparent border.

use crate::game::fast_hash::FastMap;

use super::batch::ImageKey;
use crate::game::world::Heading;
use crate::render::graphics::limits::{MAX_ATLAS_COUNT, MAX_ATLAS_DIMENSION};
use crate::render::snapshot::Cell;

/// Atlas page side length in pixels.
pub const ATLAS_SIZE: u32 = MAX_ATLAS_DIMENSION;

/// Border round each image, in pixels.
const PAD: u32 = 4;

/// Sizes each page is kept in: as it is, half and a quarter as big. The
/// GPU draws from the one nearest what is on screen, so art far off is
/// averaged and doesn't shimmer. Blocks start and end on whole pixels of
/// the smallest ([`GRID`]), and [`PAD`] leaves a pixel of border there.
pub const LEVELS: u32 = 3;

/// Pixels along one of the smallest level's.
const GRID: u32 = 1 << (LEVELS - 1);

const _: () = assert!(PAD.is_multiple_of(GRID) && ATLAS_SIZE.is_multiple_of(GRID));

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
    /// Its RGBA bytes at each level: `w * h * 4` of them, then a quarter
    /// as many each time.
    pub levels: [Vec<u8>; LEVELS as usize],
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
        let ImageKey::Cell(Cell { sprite, at, of }) = key else {
            return self.spots.get(&key).copied();
        };
        let whole = self.spots.get(&ImageKey::Entity(sprite, Heading::S))?;
        let [u0, v0, u1, v1] = whole.uv;
        let (w, h) = ((u1 - u0) / f32::from(of.0), (v1 - v0) / f32::from(of.1));
        let (u, v) = (u0 + w * f32::from(at.0), v0 + h * f32::from(at.1));
        Some(AtlasSpot {
            page: whole.page,
            uv: [u, v, u + w, v + h],
        })
    }

    /// Whether an image is in the atlas.
    pub fn contains(&self, key: ImageKey) -> bool {
        self.spot(key).is_some()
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
        let line = w as usize * 4;
        self.add_with(key, w, h, |row, out| {
            // The border repeats the nearest edge pixel.
            let from = row.clamp(0, h as i32 - 1) as usize * line;
            let px = &rgba[from..from + line];
            let (left, rest) = out.split_at_mut(PAD as usize * 4);
            let (middle, right) = rest.split_at_mut(line);
            left.as_chunks_mut::<4>().0.fill(first(px));
            middle.copy_from_slice(px);
            right.as_chunks_mut::<4>().0.fill(last(px));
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
        self.add_with(key, w, h, |row, out| {
            out.as_chunks_mut::<4>().0.fill([255, 255, 255, 0]);
            if !(0..h as i32).contains(&row) {
                return;
            }
            let from = row as usize * w as usize;
            let covered = &coverage[from..from + w as usize];
            let px = out.as_chunks_mut::<4>().0.iter_mut().skip(PAD as usize);
            for (px, &alpha) in px.zip(covered) {
                px[3] = alpha;
            }
        })
    }

    /// Reserve a block for a `w` x `h` image; `fill` writes each of its
    /// rows, borders and all, from the image's row number (below 0 and past
    /// `h` in the border).
    fn add_with(
        &mut self,
        key: ImageKey,
        w: u32,
        h: u32,
        fill: impl Fn(i32, &mut [u8]),
    ) -> Option<Upload> {
        if w == 0 || h == 0 {
            return None;
        }
        let whole = |side: u32| (side + 2 * PAD).next_multiple_of(GRID);
        let (bw, bh) = (whole(w), whole(h));
        let (page, x, y) = self.alloc(bw, bh)?;
        let mut rgba = vec![0; (bw * bh * 4) as usize];
        for (row, line) in (-(PAD as i32)..).zip(rgba.chunks_exact_mut(bw as usize * 4)) {
            fill(row, line);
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
            levels: smaller_copies(rgba, bw),
        })
    }
}

/// A block `w` pixels wide at every level.
fn smaller_copies(rgba: Vec<u8>, w: u32) -> [Vec<u8>; LEVELS as usize] {
    let mut levels = [const { Vec::new() }; LEVELS as usize];
    levels[0] = rgba;
    for i in 1..levels.len() {
        levels[i] = halved(&levels[i - 1], (w >> (i - 1)) as usize);
    }
    levels
}

/// The first pixel of a row, and the last.
fn first(px: &[u8]) -> [u8; 4] {
    px.first_chunk().copied().unwrap_or_default()
}

fn last(px: &[u8]) -> [u8; 4] {
    px.last_chunk().copied().unwrap_or_default()
}

/// RGBA pixels `w` wide at half the size: each the average of four, its
/// colour only of what is not see-through, so edges keep their colour.
fn halved(rgba: &[u8], w: usize) -> Vec<u8> {
    let px = rgba.as_chunks::<4>().0;
    let mut out = Vec::with_capacity(rgba.len() / 4);
    for two_rows in px.chunks_exact(w * 2) {
        let (upper, lower) = two_rows.split_at(w);
        let pairs = upper.as_chunks::<2>().0.iter().zip(lower.as_chunks().0);
        for (&[a, b], &[c, d]) in pairs {
            out.extend(average([a, b, c, d]));
        }
    }
    out
}

fn average(four: [[u8; 4]; 4]) -> [u8; 4] {
    let [one, ..] = four;
    // Most of the art: flat patches, and nothing at all.
    if four == [one; 4] {
        return one;
    }
    let alpha: u32 = four.iter().map(|p| u32::from(p[3])).sum();
    if alpha == 0 {
        return one;
    }
    let colour = |c: usize| {
        let sum: u32 = four.iter().map(|p| u32::from(p[c]) * u32::from(p[3])).sum();
        ((sum + alpha / 2) / alpha) as u8
    };
    [colour(0), colour(1), colour(2), ((alpha + 2) / 4) as u8]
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
        assert_eq!((up.w, up.h), (12, 12));
        let px = |c: usize, r: usize| &up.levels[0][(r * 12 + c) * 4..(r * 12 + c) * 4 + 4];
        assert_eq!(px(0, 0), [255, 0, 0, 255], "top-left border copies red");
        assert_eq!(
            px(11, 11),
            [0, 0, 255, 255],
            "bottom-right border copies blue"
        );
        let spot = atlas.spot(ImageKey::Tile(0, Heading::S)).unwrap();
        let s = ATLAS_SIZE as f32;
        assert_eq!(spot.uv, [4.0 / s, 4.0 / s, 6.0 / s, 5.0 / s]);
        assert_eq!((spot.page, up.page), (0, 0));
    }

    #[test]
    fn glyph_border_is_transparent_white() {
        let mut atlas = AtlasLayout::new();
        let up = atlas
            .add_coverage(ImageKey::Glyph(7), 1, 1, &[200])
            .unwrap();
        assert_eq!(&up.levels[0][0..4], [255, 255, 255, 0]);
        // 1x1 glyph plus border: a 12x12 block; the glyph is its fifth pixel each way.
        let centre = (4 * 12 + 4) * 4;
        assert_eq!(&up.levels[0][centre..centre + 4], [255, 255, 255, 200]);
    }

    #[test]
    fn a_doubled_picture_is_itself_again_at_the_second_level() {
        let mut atlas = AtlasLayout::new();
        // 2x2 pixels doubled: the lower right one clear, but still green.
        let four = [
            [255, 0, 0, 255],
            [0, 0, 255, 255],
            [9, 9, 9, 255],
            [0, 255, 0, 0],
        ];
        let rgba: Vec<u8> = (0..16)
            .flat_map(|i| four[(i / 8) * 2 + (i % 4) / 2])
            .collect();
        let up = atlas.add_rgba(ImageKey::Glyph(1), 4, 4, &rgba).unwrap();
        assert_eq!((up.w, up.h), (12, 12));
        assert_eq!(
            up.levels.each_ref().map(|l| l.len()),
            [12 * 12 * 4, 6 * 6 * 4, 3 * 3 * 4]
        );
        let half = up.levels[1].as_chunks::<4>().0;
        assert_eq!([half[14], half[15], half[20], half[21]], four);
    }

    #[test]
    fn an_edge_keeps_its_colour_when_averaged_with_nothing() {
        let clear = [0, 0, 0, 0];
        let red = [200, 0, 0, 255];
        let out = halved(&[red, clear, red, clear].concat(), 2);
        assert_eq!(out, [200, 0, 0, 128]);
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
        use crate::render::graphics::native::ONE_TILE;
        use crate::render::graphics::sprite_loader::SpriteLoader;
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/sprites");
        let mut files = Vec::new();
        every_sprite_file(&dir, &mut files);
        files.sort();
        assert!(files.len() > 100, "the whole sprite set: {}", files.len());
        let mut atlas = AtlasLayout::new();
        // Every file three times, the most one is loaded: as it is, as a
        // blueprint and with the floor cut away.
        let mut key = 0u64;
        for file in &files {
            let s = SpriteLoader::load_native(file, ONE_TILE).unwrap();
            // Those of shaped walls, floor paint and screens only as they are.
            let once = ["shaped", "paint", "emblems", "pictures"];
            let once = once.map(|dir| file.components().any(|c| c.as_os_str() == dir));
            for _ in 0..if once.contains(&true) { 1 } else { 3 } {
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
