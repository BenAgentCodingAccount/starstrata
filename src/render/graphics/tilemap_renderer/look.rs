//! How a tile looks: which image or colour it draws with, its light level,
//! overlay band and mirroring. The CPU and GPU renderers both draw from
//! these rules.

use super::*;

impl TilemapRenderer {
    /// Use `sprite` for a tile visual at every heading (replacing any
    /// loaded images), with its darkened and tinted copies.
    pub fn set_tile_sprite(&mut self, visual: TileVisual, sprite: Sprite) {
        self.set_tile_images(visual, HeadingImages::single(sprite));
    }

    /// Use `images` for a tile visual (replacing any loaded ones), with
    /// their darkened and tinted copies.
    pub fn set_tile_images(&mut self, visual: TileVisual, images: HeadingImages) {
        self.tile_sprites[visual.index()] = Some(images);
        self.cache_tile_images(visual);
    }

    /// Build the darkened and tinted copies of a visual's images.
    pub(super) fn cache_tile_images(&mut self, visual: TileVisual) {
        if let Some(images) = &self.tile_sprites[visual.index()] {
            for (heading, sprite) in images.images() {
                let i = tile_slot(visual, heading);
                self.tile_cache.register(i, sprite.clone());
                self.tile_tint.register(i, sprite);
            }
        }
    }

    /// The loaded default (south) image for a tile visual, if any.
    pub fn tile_sprite(&self, visual: TileVisual) -> Option<&Sprite> {
        self.tile_image(visual, Heading::S)
    }

    /// The loaded image of a tile visual for `heading`, if it has its own.
    pub fn tile_image(&self, visual: TileVisual, heading: Heading) -> Option<&Sprite> {
        self.tile_sprites[visual.index()]
            .as_ref()
            .and_then(|images| images.image(heading))
    }

    /// The loaded images of a tile visual, if any.
    pub fn tile_images(&self, visual: TileVisual) -> Option<&HeadingImages> {
        self.tile_sprites[visual.index()].as_ref()
    }

    /// The loaded cable variant sprite for a connection mask (0-15), if any.
    pub fn cable_sprite(&self, mask: u8) -> Option<&Sprite> {
        self.cable_sprites
            .get(mask as usize)
            .and_then(|s| s.as_ref())
    }

    /// The Space fallback colour (no `space.png`) at light `level`: the
    /// colour of the space background when it has no sprite.
    pub fn space_color(&self, level: u8) -> Color {
        crate::render::lighting::darken(self.styles[TileKind::Space as usize].base(), level)
    }

    /// Decide how tile `(tx, ty)` of `snapshot` looks: which sprite or colour
    /// style it draws with, its light level and its F5 overlay band.
    ///
    /// This is the single set of tile drawing rules; the CPU and GPU
    /// renderers both draw from it. `unpowered` holds the coordinates of
    /// unpowered machines (see [`unpowered_machines`]).
    ///
    /// - A cable uses the variant sprite for its connection mask, else
    ///   `cable.png`, else the cable colour.
    /// - An unpowered machine uses `machine_off.png`; without it, the machine's
    ///   normal look with a dark overlay (`dim`).
    /// - Any other tile uses its visual's sprite, else its colour style (doors
    ///   and airlocks by state). A kind drawn per heading uses the image for
    ///   the tile's heading ([`HeadingImages::pick`]), maybe mirrored.
    /// - A tile tinted by the F5 overlay is drawn unlit (level 15).
    pub fn tile_look(
        &self,
        snapshot: &RenderSnapshot,
        tx: u32,
        ty: u32,
        unpowered: &HashSet<(u32, u32)>,
    ) -> TileLook {
        let idx = (ty as usize) * (snapshot.width as usize) + (tx as usize);
        let kind = snapshot.tiles.get(idx).copied().unwrap_or(TileKind::Floor);
        let state = snapshot.tile_states.get(idx).and_then(|s| *s);

        // Light level; lighting off (F6) draws every tile at level 15.
        let level = effective_level(
            snapshot.lighting_enabled,
            snapshot.light.get(idx).copied().unwrap_or(MAX_LEVEL),
        );
        let band = tile_overlay_band(
            snapshot.atmos_overlay,
            kind,
            state,
            snapshot.atmos.pressure_pa.get(idx).copied().unwrap_or(0),
            snapshot.atmos.temperature_ck.get(idx).copied().unwrap_or(0),
        );
        let level = if band.is_some() { MAX_LEVEL } else { level };

        if kind == TileKind::Cable {
            let mask = cable_mask(snapshot, tx, ty);
            if self.cable_sprites[mask as usize].is_some() {
                return TileLook {
                    source: TileSource::Sprite(SpriteSlot::Cable(mask)),
                    level,
                    band,
                    dim: false,
                    flip_x: false,
                };
            }
        }

        let mut visual = tile_visual(kind, state);
        if kind == TileKind::Ladder {
            visual = ladder_visual(snapshot.ladder_look_at(tx, ty));
        }
        if kind == TileKind::Machine && unpowered.contains(&(tx, ty)) {
            visual = TileVisual::MachineOff;
        }
        // Without `machine_off.png`, an unpowered machine draws its normal
        // look under a dark overlay.
        let dim = visual == TileVisual::MachineOff
            && self.tile_sprites[TileVisual::MachineOff.index()].is_none();
        let base_visual = if dim { TileVisual::Machine } else { visual };

        let mut flip_x = false;
        let source = if let Some(images) = &self.tile_sprites[base_visual.index()] {
            let pick = images.pick(snapshot.heading_at(tx, ty));
            flip_x = pick.flip_x;
            TileSource::Sprite(SpriteSlot::Tile(base_visual, pick.image))
        } else if dim {
            TileSource::Style(self.styles[TileKind::Machine as usize])
        } else {
            TileSource::Style(match (kind, state) {
                (TileKind::Door, Some(TileState::Door { open: true })) => self.door_open_style,
                (TileKind::Airlock, Some(TileState::Airlock { sealed: false })) => {
                    self.airlock_unsealed_style
                }
                _ => self.styles[kind as usize],
            })
        };
        TileLook {
            source,
            level,
            band,
            dim,
            flip_x,
        }
    }
}

/// The overlay drawn over an unpowered machine that has no
/// `machine_off.png`: black at alpha 140.
pub const MACHINE_OFF_DIM: Color = Color {
    r: 0,
    g: 0,
    b: 0,
    a: 140,
};

/// The light level of empty space: unlit, or full when lighting is off.
/// The space background is drawn at this level.
pub fn background_level(lighting_enabled: bool) -> u8 {
    effective_level(lighting_enabled, 0)
}

/// Which tiles a drawing pass covers. Frames draw lit space before any
/// grid's solid tiles, so a grid beside a lit window is never hidden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TilePass {
    /// Space tiles that look different from the space background (lit, or
    /// tinted by the overlay). Unlit space is left to the background.
    LitSpace,
    /// Every tile that is not Space.
    Solid,
}

impl TilePass {
    /// Whether tile `(tx, ty)`, which looks like `look`, is drawn in this
    /// pass.
    pub fn wants(self, snapshot: &RenderSnapshot, tx: u32, ty: u32, look: &TileLook) -> bool {
        let idx = ty as usize * snapshot.width as usize + tx as usize;
        let is_space = snapshot.tiles.get(idx) == Some(&TileKind::Space);
        match self {
            TilePass::Solid => !is_space,
            TilePass::LitSpace => {
                is_space
                    && (look.level != background_level(snapshot.lighting_enabled)
                        || look.band.is_some())
            }
        }
    }
}

/// Coordinates of the unpowered machines in `snapshot`, for
/// [`TilemapRenderer::tile_look`].
pub fn unpowered_machines(snapshot: &RenderSnapshot) -> HashSet<(u32, u32)> {
    snapshot
        .power
        .unpowered_machines
        .iter()
        .map(|&(x, y)| (x as u32, y as u32))
        .collect()
}

/// Which loaded sprite a tile draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpriteSlot {
    /// A tile visual's image for a heading.
    Tile(TileVisual, Heading),
    /// The cable variant sprite for a connection mask.
    Cable(u8),
}

/// What a tile is drawn from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileSource {
    /// A loaded sprite.
    Sprite(SpriteSlot),
    /// A colour style (no sprite is loaded for it).
    Style(TileStyle),
}

/// How one tile looks: see [`TilemapRenderer::tile_look`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileLook {
    /// Sprite or colour style.
    pub source: TileSource,
    /// Light level 0-15 (15 when tinted by the overlay).
    pub level: u8,
    /// F5 overlay band, or `None` when the tile is not tinted.
    pub band: Option<u8>,
    /// Draw [`MACHINE_OFF_DIM`] over the tile.
    pub dim: bool,
    /// Mirror the sprite left to right (west drawn as mirrored east).
    pub flip_x: bool,
}

/// The cache slot of a tile visual's image for `heading`.
pub fn tile_slot(visual: TileVisual, heading: Heading) -> usize {
    visual.index() * 4 + slot(heading)
}

impl TileLook {
    /// Shade a fill colour for this tile: blended with the overlay band
    /// colour when tinted, otherwise darkened by the light level.
    pub fn shade(&self, c: Color, mode: crate::render::atmos_colors::AtmosOverlayMode) -> Color {
        match self.band {
            Some(b) => {
                let (r, g, b) =
                    blend_over_opaque((c.r, c.g, c.b), band_color(mode, b), OVERLAY_ALPHA);
                Color { r, g, b, a: c.a }
            }
            None => darken(c, self.level),
        }
    }
}

impl TileStyle {
    /// The style's fill colour (the base colour for plating).
    pub fn base(self) -> Color {
        match self {
            TileStyle::Solid(color) => color,
            TileStyle::Plating { base, .. } => base,
        }
    }
}
