// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! A kind's images, one per heading, and which one a heading draws.
//!
//! A kind drawn per heading ships `<name>_s.png`, `<name>_n.png` and
//! `<name>_e.png`; west is the east image mirrored at draw time, unless the
//! kind's definition says `mirror_west: false`, when it ships `<name>_w.png`.
//! A kind with a single `<name>.png` draws it at every heading, unmirrored.
//! Mirroring costs nothing when drawing: the GPU swaps texture coordinates
//! and the CPU reads columns backwards.
//!
//! Each image may have a glow mask beside it, `<its file name>_glow.png`
//! (`site_glow.png`, `machine_s_glow.png`): the same size, only the pixels
//! that give off light. The GPU draws them unlit, and blooms them.

#![cfg(feature = "graphics")]

use std::path::Path;

use crate::game::heading::{Heading, HeadingDef};
use crate::render::graphics::sprite_loader::{Sprite, SpriteLoader};
use crate::render::graphics_errors::GraphicsError;

/// The image slot of a heading, `0..4`, for per-heading storage and cache
/// keys: S 0, N 1, E 2, W 3.
pub const fn slot(heading: Heading) -> usize {
    match heading {
        Heading::S => 0,
        Heading::N => 1,
        Heading::E => 2,
        Heading::W => 3,
    }
}

/// Which stored image a heading draws, and whether it is mirrored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pick {
    /// The heading whose image is drawn.
    pub image: Heading,
    /// Mirror it left to right.
    pub flip_x: bool,
}

/// A kind's images: the default (south) one always, the others when the kind
/// has them.
#[derive(Debug, Clone)]
pub struct HeadingImages {
    /// Images by [`slot`]; slot 0 (south) is always present.
    images: [Option<Sprite>; 4],
    /// Each image's glow mask, by [`slot`], when it has one.
    glows: [Option<Sprite>; 4],
}

impl HeadingImages {
    /// A set from its images: `south` always, the others when the kind has
    /// them.
    pub fn new(
        south: Sprite,
        north: Option<Sprite>,
        east: Option<Sprite>,
        west: Option<Sprite>,
    ) -> Self {
        HeadingImages {
            images: [Some(south), north, east, west],
            glows: [None, None, None, None],
        }
    }

    /// One image for every heading.
    pub fn single(sprite: Sprite) -> Self {
        HeadingImages {
            images: [Some(sprite), None, None, None],
            glows: [None, None, None, None],
        }
    }

    /// Load the images of the kind whose plain file is `path`
    /// (`<dir>/<name>.png`), as its definition `heading` asks. Each covers
    /// `tiles`, and comes at the native resolution
    /// ([`SpriteLoader::load_native`]).
    ///
    /// The south image is `<name>.png`, or `<name>_s.png` when that is
    /// missing; an error when neither loads. For a kind drawn per heading
    /// (`sprite_per_heading`), `<name>_n.png` and `<name>_e.png` are loaded
    /// when present, and `<name>_w.png` too when it doesn't mirror west
    /// (`mirror_west: false`). A missing optional image is not an error:
    /// its heading draws the fallback (see [`Self::pick`]).
    pub fn load(
        path: &Path,
        heading: HeadingDef,
        tiles: (f32, f32),
    ) -> Result<Self, GraphicsError> {
        let load = |path: &Path| SpriteLoader::load_native(path, tiles);
        let plain = path.is_file();
        let south = if plain {
            load(path)?
        } else {
            load(&with_suffix(path, "_s"))?
        };
        let mut images = if heading.sprite_per_heading {
            let optional = |suffix: &str| load(&with_suffix(path, suffix)).ok();
            let west = if heading.mirror_west {
                None
            } else {
                optional("_w")
            };
            Self::new(south, optional("_n"), optional("_e"), west)
        } else {
            Self::single(south)
        };
        let south_name = if plain { "" } else { "_s" };
        for (slot, suffix) in [south_name, "_n", "_e", "_w"].into_iter().enumerate() {
            let glow = with_suffix(path, &format!("{suffix}_glow"));
            images.set_glow(slot, load(&glow).ok());
        }
        Ok(images)
    }

    /// Give the image in `slot` the glow mask `glow`, when it has an image
    /// of the same size (a mask that does not fit is dropped).
    fn set_glow(&mut self, slot: usize, glow: Option<Sprite>) {
        let fits = |g: &Sprite| {
            self.images[slot]
                .as_ref()
                .is_some_and(|s| s.width() == g.width() && s.height() == g.height())
        };
        self.glows[slot] = glow.filter(fits);
    }

    /// The glow mask of the stored image for `heading`, if it has one.
    pub fn glow(&self, heading: Heading) -> Option<&Sprite> {
        self.glows[slot(heading)].as_ref()
    }

    /// Every glow mask with its image's heading, south first.
    pub fn glows(&self) -> impl Iterator<Item = (Heading, &Sprite)> {
        Heading::ALL
            .into_iter()
            .filter_map(|h| self.glow(h).map(|s| (h, s)))
    }

    /// Every stored image, to change in place (a label laid on).
    pub fn images_mut(&mut self) -> impl Iterator<Item = &mut Sprite> {
        self.images.iter_mut().flatten()
    }

    /// The default (south) image.
    pub fn south(&self) -> &Sprite {
        self.images[0]
            .as_ref()
            .expect("the south image is always set")
    }

    /// The stored image for `heading`, if the kind has its own.
    pub fn image(&self, heading: Heading) -> Option<&Sprite> {
        self.images[slot(heading)].as_ref()
    }

    /// Every stored image with its heading, south first.
    pub fn images(&self) -> impl Iterator<Item = (Heading, &Sprite)> {
        Heading::ALL
            .into_iter()
            .filter_map(|h| self.image(h).map(|s| (h, s)))
    }

    /// The image `heading` draws:
    ///
    /// - its own image, when the kind has one;
    /// - for west without its own, the east image mirrored;
    /// - otherwise the south image, unmirrored.
    pub fn pick(&self, heading: Heading) -> Pick {
        if self.image(heading).is_some() {
            return Pick {
                image: heading,
                flip_x: false,
            };
        }
        if heading == Heading::W && self.image(Heading::E).is_some() {
            return Pick {
                image: Heading::E,
                flip_x: true,
            };
        }
        Pick {
            image: Heading::S,
            flip_x: false,
        }
    }

    /// The sprite `heading` draws and whether it is mirrored.
    pub fn sprite_for(&self, heading: Heading) -> (&Sprite, bool) {
        let pick = self.pick(heading);
        let sprite = self.image(pick.image).unwrap_or_else(|| self.south());
        (sprite, pick.flip_x)
    }
}

/// `<dir>/<name><suffix>.<ext>` for `path` = `<dir>/<name>.<ext>`.
pub(crate) fn with_suffix(path: &Path, suffix: &str) -> std::path::PathBuf {
    let mut name = path.file_stem().unwrap_or_default().to_os_string();
    name.push(suffix);
    if let Some(ext) = path.extension() {
        name.push(".");
        name.push(ext);
    }
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::graphics::native::ONE_TILE;

    fn tagged(tag: u8) -> Sprite {
        Sprite::new_test(1, 1, tag, 0, 0, 255)
    }

    fn red(sprite: &Sprite) -> u8 {
        sprite.as_bytes()[0]
    }

    fn set(n: bool, e: bool, w: bool) -> HeadingImages {
        HeadingImages {
            images: [
                Some(tagged(1)),
                n.then(|| tagged(2)),
                e.then(|| tagged(3)),
                w.then(|| tagged(4)),
            ],
            glows: [None, None, None, None],
        }
    }

    #[test]
    fn a_single_image_draws_every_heading_unmirrored() {
        let images = HeadingImages::single(tagged(1));
        for h in Heading::ALL {
            let (sprite, flip) = images.sprite_for(h);
            assert_eq!((red(sprite), flip), (1, false), "{h:?}");
        }
    }

    #[test]
    fn a_full_set_draws_its_own_images_and_mirrors_east_for_west() {
        let images = set(true, true, false);
        let got: Vec<_> = Heading::ALL
            .iter()
            .map(|&h| {
                let (s, f) = images.sprite_for(h);
                (red(s), f)
            })
            .collect();
        assert_eq!(got, vec![(1, false), (2, false), (3, false), (3, true)]);
    }

    #[test]
    fn its_own_west_image_is_drawn_unmirrored() {
        let images = set(true, true, true);
        let (sprite, flip) = images.sprite_for(Heading::W);
        assert_eq!((red(sprite), flip), (4, false));
    }

    #[test]
    fn missing_images_fall_back_to_south() {
        let images = set(false, false, false);
        assert_eq!(
            images.pick(Heading::N),
            Pick {
                image: Heading::S,
                flip_x: false
            }
        );
        assert_eq!(images.pick(Heading::W).image, Heading::S);
    }

    #[test]
    fn slots_are_distinct_and_in_range() {
        let mut seen: Vec<usize> = Heading::ALL.iter().map(|&h| slot(h)).collect();
        seen.sort_unstable();
        assert_eq!(seen, vec![0, 1, 2, 3]);
    }

    #[test]
    fn glow_masks_load_beside_their_images() {
        let per_heading = HeadingDef {
            sprite_per_heading: true,
            ..HeadingDef::default()
        };
        let machine = HeadingImages::load(
            Path::new("assets/sprites/tiles/machine.png"),
            per_heading,
            ONE_TILE,
        )
        .unwrap();
        let glowing: Vec<_> = machine.glows().map(|(h, _)| h).collect();
        assert_eq!(glowing, [Heading::S, Heading::N, Heading::E]);
        let lamp = HeadingImages::load(
            Path::new("assets/sprites/tiles/lamp.png"),
            HeadingDef::default(),
            ONE_TILE,
        )
        .unwrap();
        assert!(lamp.glow(Heading::S).is_some());
        let floor = HeadingImages::load(
            Path::new("assets/sprites/tiles/floor.png"),
            HeadingDef::default(),
            ONE_TILE,
        )
        .unwrap();
        assert_eq!(floor.glows().count(), 0, "no mask, no glow");
    }

    #[test]
    fn a_mask_of_the_wrong_size_is_dropped() {
        let mut images = HeadingImages::single(tagged(1));
        images.set_glow(0, Some(Sprite::new_test(2, 2, 9, 9, 9, 255)));
        assert!(images.glow(Heading::S).is_none());
        images.set_glow(0, Some(tagged(7)));
        assert_eq!(images.glow(Heading::S).map(red), Some(7));
    }

    #[test]
    fn suffixes_go_before_the_extension() {
        let p = Path::new("tiles/machine.png");
        assert_eq!(with_suffix(p, "_e"), Path::new("tiles/machine_e.png"));
    }
}
