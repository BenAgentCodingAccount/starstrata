//! Tile images picked by a side mask (**N = 1, E = 2, S = 4, W = 8**): the
//! cable variants, what joins its neighbours (walls, windows, rock) and the
//! open-space ledges. One set holds the 16 images with their darkened and
//! overlay-tinted copies.

use std::path::Path;

use crate::render::atmos_colors::AtmosOverlayMode;
use crate::render::graphics::heading_images::with_suffix;
use crate::render::graphics::native::ONE_TILE;
use crate::render::graphics::sprite_loader::{Sprite, SpriteLoader};
use crate::render::lighting::{DarkenedCache, TintedCache};
use crate::render::snapshot::RenderSnapshot;

/// The letters of a side mask's set bits, in the order n, e, s, w
/// (mask 10 is `"ew"`); empty for mask 0.
pub fn mask_letters(mask: u8) -> String {
    [(1, 'n'), (2, 'e'), (4, 's'), (8, 'w')]
        .into_iter()
        .filter(|&(bit, _)| mask & bit != 0)
        .map(|(_, letter)| letter)
        .collect()
}

/// File name of the image `name` for a side mask: the letters of the set
/// bits in the order n, e, s, w, or `none` for mask 0. Example: mask 10
/// (E+W) of `cable` is `cable_ew.png`.
pub fn mask_file_name(name: &str, mask: u8) -> String {
    match mask_letters(mask) {
        letters if letters.is_empty() => format!("{name}_none.png"),
        letters => format!("{name}_{letters}.png"),
    }
}

/// The sides of tile `(x, y)` whose neighbour is in bounds and `holds`,
/// given that neighbour's row-major index. Diagonals never count.
pub fn side_mask(snapshot: &RenderSnapshot, x: u32, y: u32, holds: impl Fn(usize) -> bool) -> u8 {
    let (w, h) = (snapshot.width as usize, snapshot.height as usize);
    let (x, y) = (x as usize, y as usize);
    let idx = y * w + x;
    let mut mask = 0;
    if y > 0 && holds(idx - w) {
        mask |= 1;
    }
    if x + 1 < w && holds(idx + 1) {
        mask |= 2;
    }
    if y + 1 < h && holds(idx + w) {
        mask |= 4;
    }
    if x > 0 && holds(idx - 1) {
        mask |= 8;
    }
    mask
}

/// Side mask `mask` turned `turns` quarter turns clockwise: each side moves
/// on round N, E, S, W (a north-south cable turned once runs east-west).
pub fn turn_mask(mask: u8, turns: u8) -> u8 {
    let k = turns % 4;
    let m = mask & 15;
    ((m << k) | (m >> ((4 - k) % 4))) & 15
}

/// Up to 16 images by side mask, each with its copies for every light
/// level and overlay band, made when first drawn.
#[derive(Debug, Default)]
pub struct MaskSprites {
    /// The image for each mask, if loaded.
    pub(super) sprites: [Option<Sprite>; 16],
    /// Each image's glow mask (`<its file name>_glow.png`), if it has one.
    glows: [Option<Sprite>; 16],
    darkened: DarkenedCache,
    tinted: TintedCache,
}

impl MaskSprites {
    /// An empty set.
    pub fn new() -> Self {
        Self::default()
    }

    /// The image for `mask` (0-15), if loaded.
    pub fn get(&self, mask: u8) -> Option<&Sprite> {
        self.sprites.get(usize::from(mask)).and_then(|s| s.as_ref())
    }

    /// The glow mask of the image for `mask`, if it has one.
    pub fn glow(&self, mask: u8) -> Option<&Sprite> {
        self.glows.get(usize::from(mask)).and_then(|s| s.as_ref())
    }

    /// Use `sprite` for `mask`, with its darkened and tinted copies.
    pub fn set(&mut self, mask: u8, sprite: Sprite) {
        let slot = usize::from(mask);
        self.darkened.register(slot, sprite.clone());
        self.tinted.register(slot, &sprite);
        self.sprites[slot] = Some(sprite);
    }

    /// Load the images of `masks` from `dir`, named by `file_name`, with
    /// their glow masks. A
    /// missing `dir` loads nothing and warns nothing (the art may not be
    /// there yet); in an existing one, each missing file adds a warning so
    /// a misnamed file gets noticed.
    pub fn load(
        &mut self,
        dir: &Path,
        masks: impl IntoIterator<Item = u8>,
        file_name: impl Fn(u8) -> String,
    ) -> Vec<String> {
        let mut warnings = Vec::new();
        if !dir.is_dir() {
            return warnings;
        }
        for mask in masks {
            let path = dir.join(file_name(mask));
            match SpriteLoader::load_native(&path, ONE_TILE) {
                Ok(sprite) => {
                    let glow = with_suffix(&path, "_glow");
                    self.glows[usize::from(mask)] = glow
                        .is_file()
                        .then(|| SpriteLoader::load_native(&glow, ONE_TILE).ok())
                        .flatten();
                    self.set(mask, sprite);
                }
                Err(_) => {
                    warnings.push(format!("Failed to load tile sprite: {}", path.display()));
                }
            }
        }
        warnings
    }

    /// The copy to draw for `mask`: tinted for an overlay `band`, else
    /// darkened to light `level`, else the image itself. The flag is true
    /// when the copy is already tinted.
    pub fn pick(
        &self,
        mask: u8,
        level: u8,
        mode: AtmosOverlayMode,
        band: Option<u8>,
    ) -> (bool, Option<&Sprite>) {
        let slot = usize::from(mask);
        if let Some(tinted) = band.and_then(|b| self.tinted.get(slot, mode, b)) {
            return (true, Some(tinted));
        }
        let sprite = self.darkened.get(slot, level).or(self.get(mask));
        (false, sprite)
    }
}
