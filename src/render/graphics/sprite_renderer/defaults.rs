//! The game's entity sprites, from the sprite keys in the defs
//! ([`SpriteRegistry`]): which file each sprite id loads, its size in
//! tiles, and what stands in when the file is missing.

use std::path::Path;

use super::{SpriteDef, SpriteRenderer};
use crate::game::Defs;
use crate::render::graphics::blueprint_tint::make_blueprint;
use crate::render::graphics::heading_images::HeadingImages;
use crate::render::graphics::native::ONE_TILE;
use crate::render::graphics::sprite_loader::SpriteLoader;
use crate::render::sprite_registry::{SpriteRegistry, SpriteShape};

/// A character: 1 tile wide, 1.5 tall, standing on its tile.
const CHARACTER: SpriteDef = SpriteDef {
    size_tiles: (1.0, 1.5),
    anchor: (0.5, 1.0),
};

/// How big a loose item is drawn, in tiles.
const ITEM_SIZE: f32 = 0.66;

/// A loose item: its middle on the middle of its tile.
const ITEM: SpriteDef = SpriteDef {
    size_tiles: (ITEM_SIZE, ITEM_SIZE),
    anchor: (0.5, 0.5 + 0.5 / ITEM_SIZE),
};

/// How big a sprite of `shape` is drawn. An object covers its footprint,
/// standing on the left tile of its bottom row (the reactor's 2 x 2: its
/// own tile, the one to its right and the two above).
pub fn sprite_def(shape: SpriteShape) -> SpriteDef {
    match shape {
        SpriteShape::Character => CHARACTER,
        SpriteShape::OneTile => SpriteDef::default(),
        SpriteShape::Item => ITEM,
        SpriteShape::Footprint(w, h) => {
            let (w, h) = (f32::from(w.max(1)), f32::from(h.max(1)));
            SpriteDef {
                size_tiles: (w, h),
                anchor: (0.5 / w, 1.0),
            }
        }
    }
}

impl SpriteRenderer {
    /// Register every sprite `defs` name, from `sprite_dir`. Returns a
    /// warning for each missing file. A sprite with a fallback (an item:
    /// the generic item; a crew role: plain crew) then uses that sprite's
    /// images.
    ///
    /// A kind drawn per heading ships `<key>_s.png`, `_n` and `_e` instead
    /// of `<key>.png` (see [`HeadingImages::load`]). A medicine's label
    /// is laid on in its colour ([`super::labels`]).
    ///
    /// Tile sprites are loaded separately, by
    /// [`crate::render::graphics::tilemap_renderer::TilemapRenderer::load_tile_sprites`].
    pub fn register_def_sprites(&mut self, sprite_dir: &Path, defs: &Defs) -> Vec<String> {
        let mut warnings = Vec::new();
        let floor = SpriteLoader::load_native(&sprite_dir.join("tiles/floor.png"), ONE_TILE).ok();
        for entry in SpriteRegistry::new(defs).entries() {
            let def = sprite_def(entry.shape);
            let path = sprite_dir.join(entry.file());
            if let Ok(mut images) = HeadingImages::load(&path, entry.heading, def.size_tiles) {
                let label = entry
                    .label
                    .zip(super::labels::label_beside(&path, def.size_tiles));
                if let Some((tint, mask)) = label {
                    super::labels::bake_label(&mut images, &mask, tint);
                }
                // What is laid under floors keeps its colour, which tells it
                // from the others.
                if entry.ghost && !entry.key.starts_with("subfloor/") {
                    for image in images.images_mut() {
                        make_blueprint(image, floor.as_ref());
                    }
                }
                self.register_images(entry.id, images, def);
                continue;
            }
            warnings.push(format!(
                "Failed to load {} sprite: {}",
                entry.key,
                path.display()
            ));
            let stand_in = entry.fallback.and_then(|other| self.images(other));
            if let Some((images, _)) = stand_in {
                let images = images.clone();
                self.register_images(entry.id, images, def);
            }
        }
        warnings
    }
}
