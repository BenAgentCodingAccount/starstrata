//! Pictures of what stands on a floor plate with the plate cut away, to
//! draw over painted floor. Every picture has a bare plate round the thing,
//! pixel for pixel `tiles/floor.png`, and its shadow in the plate's darkest
//! shade.

use super::*;

/// How dark the shadow falls on paint: as dark as it is on bare plate.
const SHADOW_ALPHA: u8 = 60;

/// `images` with `floor` cut away and the shadow see-through.
fn cut_plate(images: &HeadingImages, floor: &Sprite) -> HeadingImages {
    let mut images = images.clone();
    let plate = floor.as_bytes();
    // The plate's lower left pixel is of its darkest shade.
    let corner = (floor.height() as usize - 1) * floor.width() as usize * 4;
    let shade = &plate[corner..corner + 4];
    for image in images.images_mut() {
        if (image.width(), image.height()) != (floor.width(), floor.height()) {
            continue;
        }
        let (pixels, _) = image.pixels_mut().as_chunks_mut::<4>();
        for (px, under) in pixels.iter_mut().zip(plate.as_chunks::<4>().0) {
            if px[..] == *under {
                px.fill(0);
            } else if px[..] == *shade {
                *px = [0, 0, 0, SHADOW_ALPHA];
            }
        }
    }
    images
}

impl TilemapRenderer {
    /// Make the cut pictures of every tile that stands on a floor plate.
    pub(super) fn cut_tiles(&mut self) {
        let Some(floor) = self.tile_sprite(TileVisual::Floor).cloned() else {
            return;
        };
        for visual in TileVisual::ALL {
            let on_plate =
                visual != TileVisual::Floor && visual.kind().is_some_and(TileKind::has_floor_plate);
            self.cut[visual.index()] = self.tile_sprites[visual.index()]
                .as_ref()
                .filter(|_| on_plate)
                .map(|images| cut_plate(images, &floor));
        }
    }

    /// The images of a tile visual with the floor plate cut away, if it
    /// stands on one.
    pub fn cut_images(&self, visual: TileVisual) -> Option<&HeadingImages> {
        self.cut[visual.index()].as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plate_goes_and_its_shadow_darkens_what_is_under() {
        // A plate of two shades: light, and dark along its lower edge.
        let plate = |_, y| match y {
            0 => [200, 200, 200, 255],
            _ => [120, 120, 120, 255],
        };
        let floor = Sprite::new_test_fn(3, 2, plate);
        let thing = Sprite::new_test_fn(3, 2, |x, y| match (x, y) {
            (0, 0) => [200, 60, 60, 255],
            (1, 0) => [120, 120, 120, 255],
            _ => plate(x, y),
        });
        let cut = cut_plate(&HeadingImages::single(thing), &floor);
        let px = cut.south().as_bytes();
        assert_eq!(px[..4], [200, 60, 60, 255], "the thing stays");
        assert_eq!(px[4..8], [0, 0, 0, SHADOW_ALPHA]);
        assert!(px[8..].iter().all(|&b| b == 0), "the plate is gone");
    }
}
