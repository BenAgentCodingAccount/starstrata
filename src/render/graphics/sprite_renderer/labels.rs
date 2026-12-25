//! Medicine labels: a bottle, pill bottle or medipen ships a plain label
//! mask beside its picture, `<key>_label.png` (the same size, transparent
//! but for the label, drawn light), and each kind's picture has it laid
//! on in its main reagent's colour
//! ([`crate::render::sprite_registry::label_tint`]) when it loads. One
//! picture then serves every reagent, and both renderers draw the result
//! as any other sprite.

use std::path::Path;

use crate::render::graphics::heading_images::HeadingImages;
use crate::render::graphics::sprite_loader::{Sprite, SpriteLoader};

/// The label mask beside picture `path` (`bottle.png`: `bottle_label.png`),
/// if there is one, covering `tiles` as the picture does.
pub fn label_beside(path: &Path, tiles: (f32, f32)) -> Option<Sprite> {
    let stem = path.file_stem()?.to_str()?;
    let label = path.with_file_name(format!("{stem}_label.png"));
    SpriteLoader::load_native(&label, tiles).ok()
}

/// Lay `label` on every image of `images` the same size as it, each of its
/// pixels in `tint` shaded as the mask is (a mask pixel's brightness
/// scales the tint).
pub fn bake_label(images: &mut HeadingImages, label: &Sprite, tint: (u8, u8, u8)) {
    let tint = [tint.0, tint.1, tint.2];
    for image in images.images_mut() {
        if (image.width(), image.height()) != (label.width(), label.height()) {
            continue;
        }
        let mask = label.as_bytes().as_chunks::<4>().0;
        for (out, m) in image
            .pixels_mut()
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(mask)
        {
            if m[3] == 0 {
                continue;
            }
            for c in 0..3 {
                out[c] = (u16::from(m[c]) * u16::from(tint[c]) / 255) as u8;
            }
            out[3] = 255;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_takes_the_tint_shaded_by_the_mask_and_leaves_the_rest() {
        let bottle = Sprite::new_test(2, 1, 10, 20, 30, 255);
        let mut images = HeadingImages::single(bottle);
        // The left pixel is label (full white), the right not.
        let label = Sprite::new_test_fn(2, 1, |x, _| {
            if x == 0 {
                [255, 255, 255, 255]
            } else {
                [0, 0, 0, 0]
            }
        });
        bake_label(&mut images, &label, (200, 100, 50));
        assert_eq!(
            &images.south().as_bytes()[..8],
            &[200, 100, 50, 255, 10, 20, 30, 255]
        );
    }

    #[test]
    fn a_label_of_the_wrong_size_is_ignored() {
        let mut images = HeadingImages::single(Sprite::new_test(2, 2, 1, 2, 3, 255));
        bake_label(
            &mut images,
            &Sprite::new_test(1, 1, 255, 255, 255, 255),
            (9, 9, 9),
        );
        assert!(images
            .south()
            .as_bytes()
            .chunks(4)
            .all(|p| p == [1, 2, 3, 255]));
    }
}
