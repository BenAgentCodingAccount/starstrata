//! The resolution all art is drawn at: [`TILE_PX`] pixels to a tile, said
//! here and nowhere else.
//!
//! A picture's own resolution follows from its file: its size in pixels
//! against the tiles it covers. One drawn coarser is enlarged once, as it
//! loads ([`to_native`]), by repeating its pixels, so old and new art stand
//! side by side and whatever lays one picture over another (glow masks,
//! labels, blueprints) finds them the same size. Nothing is scaled again
//! while drawing: the GPU samples the enlarged picture.
//!
//! How big a thing is on screen never depends on this: renderers size
//! pictures in tiles.

use crate::render::graphics::sprite_loader::Sprite;

/// Pixels along one tile of the art, and the zoom at which a pixel of it is
/// a pixel of the screen.
pub const TILE_PX: u32 = 64;

/// Zooms, in screen pixels to a tile, at which every pixel of the art is as
/// big as every other: whole multiples of [`TILE_PX`], and its halves, for
/// which the GPU keeps smaller copies of the art.
pub const CRISP: [f32; 6] = {
    let px = TILE_PX as f32;
    [px / 4.0, px / 2.0, px, 2.0 * px, 3.0 * px, 4.0 * px]
};

/// How far from a crisp zoom one is still near it, as a factor.
const NEAR: f32 = 1.13;

/// The crisp zoom ([`CRISP`]) `zoom` is near, if any.
pub fn crisp_near(zoom: f32) -> Option<f32> {
    let near = |c: &f32| zoom / c < NEAR && c / zoom < NEAR;
    CRISP.into_iter().find(near)
}

/// The zoom of a start zoom setting of `percent`: at 100 a pixel of the art
/// is a pixel of the screen.
pub fn zoom_at(percent: u32) -> f32 {
    TILE_PX as f32 * percent as f32 / 100.0
}

/// The size in tiles of a picture that covers one.
pub const ONE_TILE: (f32, f32) = (1.0, 1.0);

/// The pixels of a picture that covers `tiles`, at the native resolution.
pub fn native_size(tiles: (f32, f32)) -> (u32, u32) {
    let px = |t: f32| ((t * TILE_PX as f32).round() as u32).max(1);
    (px(tiles.0), px(tiles.1))
}

/// `sprite`, which covers `tiles`, at no less than the native resolution:
/// itself when it is drawn at it (or finer), else enlarged by repeating
/// pixels, evenly when the native size is a whole multiple of its own.
pub fn to_native(sprite: Sprite, tiles: (f32, f32)) -> Sprite {
    let (w, h) = (sprite.width(), sprite.height());
    let (to_w, to_h) = native_size(tiles);
    if w == 0 || h == 0 || (w >= to_w && h >= to_h) {
        return sprite;
    }
    let (to_w, to_h) = (to_w.max(w), to_h.max(h));
    let from = sprite.as_bytes().as_chunks::<4>().0;
    let mut out = Vec::with_capacity((to_w * to_h * 4) as usize);
    for y in 0..to_h {
        let row = (y * h / to_h * w) as usize;
        let row = &from[row..row + w as usize];
        out.extend((0..to_w).flat_map(|x| row[(x * w / to_w) as usize]));
    }
    Sprite::from_rgba(to_w, to_h, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every pixel different.
    fn numbered(w: u32, h: u32) -> Sprite {
        Sprite::new_test_fn(w, h, |x, y| [x as u8, y as u8, 7, 255])
    }

    fn at(s: &Sprite, x: u32, y: u32) -> [u8; 4] {
        s.as_bytes().as_chunks::<4>().0[(y * s.width() + x) as usize]
    }

    #[test]
    fn coarse_art_is_doubled_pixel_for_pixel() {
        let (w, h) = (TILE_PX / 2, TILE_PX * 3 / 4);
        let big = to_native(numbered(w, h), (1.0, 1.5));
        assert_eq!((big.width(), big.height()), (TILE_PX, TILE_PX * 3 / 2));
        for (x, y) in [(0, 0), (1, 1), (2, 0), (TILE_PX - 1, 5), (9, TILE_PX)] {
            assert_eq!(at(&big, x, y), [(x / 2) as u8, (y / 2) as u8, 7, 255]);
        }
    }

    #[test]
    fn only_zooms_near_a_crisp_one_are_caught() {
        let px = TILE_PX as f32;
        assert_eq!(crisp_near(px * 1.1), Some(px));
        assert_eq!(crisp_near(px / 2.0 * 0.92), Some(px / 2.0));
        assert_eq!(crisp_near(px * 1.4), None);
        assert_eq!(zoom_at(150), px * 1.5);
    }

    #[test]
    fn native_and_finer_art_is_left_alone() {
        for side in [TILE_PX, 2 * TILE_PX] {
            let same = to_native(numbered(side, side), ONE_TILE);
            assert_eq!(same.as_bytes(), numbered(side, side).as_bytes());
        }
    }

    #[test]
    fn the_same_pixels_are_coarse_or_native_by_the_tiles_they_cover() {
        let two = to_native(numbered(TILE_PX, TILE_PX), (2.0, 2.0));
        assert_eq!(two.width(), 2 * TILE_PX);
    }

    #[test]
    fn an_odd_size_still_fills_its_tile() {
        let s = to_native(numbered(48, 48), ONE_TILE);
        assert_eq!((s.width(), s.height()), (TILE_PX, TILE_PX));
        assert_eq!(at(&s, TILE_PX - 1, TILE_PX - 1), [47, 47, 7, 255]);
    }
}
