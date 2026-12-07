//! The game's entity sprites: which file each sprite id loads, its size in
//! tiles, and what stands in when the file is missing.

use std::path::Path;

use super::{SpriteDef, SpriteRenderer};
use crate::game::heading::HeadingDef;
use crate::render::graphics::heading_images::HeadingImages;
use crate::render::snapshot::SpriteId;
use crate::render::snapshot::{
    BATTERY_SPRITE, CABLE_COIL_SPRITE, ENGINEER_SPRITE, MACHINE_PARTS_SPRITE, PLAYER_SPRITE,
    QUARTERMASTER_SPRITE, RATION_SPRITE, REACTOR_SPRITE, STEEL_SHEET_SPRITE, WRENCH_SPRITE,
};
use crate::render::snapshot::{CREW_SPRITE, ITEM_SPRITE};

/// A character: 1 tile wide, 1.5 tall, standing on its tile.
const CHARACTER: SpriteDef = SpriteDef {
    size_tiles: (1.0, 1.5),
    anchor: (0.5, 1.0),
};

/// One tile, standing on its tile.
const ONE_TILE: SpriteDef = SpriteDef {
    size_tiles: (1.0, 1.0),
    anchor: (0.5, 1.0),
};

/// The reactor: 2×2 tiles, covering its own tile, the one to its right and
/// the two above.
const REACTOR: SpriteDef = SpriteDef {
    size_tiles: (2.0, 2.0),
    anchor: (0.25, 1.0),
};

/// Characters turn, and are drawn per heading, west mirroring east.
const TURNS: HeadingDef = HeadingDef {
    oriented: true,
    sprite_per_heading: true,
    mirror_west: true,
};

/// Drawn the same at every heading.
const FIXED: HeadingDef = HeadingDef {
    oriented: false,
    sprite_per_heading: false,
    mirror_west: true,
};

/// What happens when a sprite's file is missing.
#[derive(Clone, Copy, PartialEq)]
enum Missing {
    /// Warn; nothing is registered.
    Warn,
    /// Warn, and use the already-loaded sprite `id` instead.
    WarnUse(SpriteId),
    /// Silently use the already-loaded sprite `id` instead.
    Use(SpriteId),
}

/// Every default sprite, in load order: a fallback must come before the
/// sprites that fall back to it. Paths are relative to the sprite folder;
/// a kind drawn per heading ships `<name>_s.png`, `_n` and `_e` instead of
/// `<name>.png` (see [`HeadingImages::load`]). Characters mirror east for
/// west.
const DEFAULT_SPRITES: &[(SpriteId, &str, SpriteDef, HeadingDef, Missing)] = &[
    (
        PLAYER_SPRITE,
        "entities/player.png",
        CHARACTER,
        TURNS,
        Missing::Warn,
    ),
    (
        CREW_SPRITE,
        "entities/crew.png",
        CHARACTER,
        TURNS,
        Missing::Warn,
    ),
    (
        ITEM_SPRITE,
        "entities/item.png",
        ONE_TILE,
        FIXED,
        Missing::Warn,
    ),
    (
        REACTOR_SPRITE,
        "entities/reactor.png",
        REACTOR,
        FIXED,
        Missing::Warn,
    ),
    (
        WRENCH_SPRITE,
        "entities/items/wrench.png",
        ONE_TILE,
        FIXED,
        Missing::WarnUse(ITEM_SPRITE),
    ),
    (
        RATION_SPRITE,
        "entities/items/ration.png",
        ONE_TILE,
        FIXED,
        Missing::WarnUse(ITEM_SPRITE),
    ),
    (
        BATTERY_SPRITE,
        "entities/items/battery.png",
        ONE_TILE,
        FIXED,
        Missing::WarnUse(ITEM_SPRITE),
    ),
    (
        STEEL_SHEET_SPRITE,
        "entities/items/steel_sheet.png",
        ONE_TILE,
        FIXED,
        Missing::Use(ITEM_SPRITE),
    ),
    (
        CABLE_COIL_SPRITE,
        "entities/items/cable_coil.png",
        ONE_TILE,
        FIXED,
        Missing::Use(ITEM_SPRITE),
    ),
    (
        MACHINE_PARTS_SPRITE,
        "entities/items/machine_parts.png",
        ONE_TILE,
        FIXED,
        Missing::Use(ITEM_SPRITE),
    ),
    (
        ENGINEER_SPRITE,
        "entities/crew_engineer.png",
        CHARACTER,
        TURNS,
        Missing::WarnUse(CREW_SPRITE),
    ),
    (
        QUARTERMASTER_SPRITE,
        "entities/crew_quartermaster.png",
        CHARACTER,
        TURNS,
        Missing::WarnUse(CREW_SPRITE),
    ),
];

impl SpriteRenderer {
    /// Register every default sprite from `sprite_dir`. Returns a warning
    /// for each missing file that should be there.
    ///
    /// Tile sprites are loaded separately, by
    /// [`crate::render::graphics::tilemap_renderer::TilemapRenderer::load_tile_sprites`].
    pub fn register_default_sprites(&mut self, sprite_dir: &Path) -> Vec<String> {
        let mut warnings = Vec::new();
        for &(id, file, def, heading, missing) in DEFAULT_SPRITES {
            let path = sprite_dir.join(file);
            if let Ok(images) = HeadingImages::load(&path, heading) {
                self.register_images(id, images, def);
                continue;
            }
            if !matches!(missing, Missing::Use(_)) {
                warnings.push(format!("Failed to load {file} sprite: {}", path.display()));
            }
            let stand_in = match missing {
                Missing::WarnUse(other) | Missing::Use(other) => self.images(other),
                Missing::Warn => None,
            };
            if let Some((images, _)) = stand_in {
                let images = images.clone();
                self.register_images(id, images, def);
            }
        }
        warnings
    }
}
