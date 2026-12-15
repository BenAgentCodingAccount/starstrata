//! How a tile looks: which image or colour it draws with, its light level,
//! overlay band and mirroring. The CPU and GPU renderers both draw from
//! these rules.

use super::*;
use crate::game::world::{SubfloorKind, SubfloorSet};

impl TilemapRenderer {
    /// Use `sprite` for a tile visual at every heading (replacing any
    /// loaded images), with its darkened and tinted copies.
    pub fn set_tile_sprite(&mut self, visual: TileVisual, sprite: Sprite) {
        self.set_tile_images(visual, HeadingImages::single(sprite));
    }

    /// Use `sprite` as the open-space ledge for side mask `mask` (1-15),
    /// with its darkened and tinted copies.
    pub fn set_ledge_sprite(&mut self, mask: u8, sprite: Sprite) {
        self.ledges.set(mask, sprite);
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

    /// The loaded image of subfloor kind `kind` for side mask `mask`
    /// (0-15), if any.
    pub fn laid_sprite(&self, kind: SubfloorKind, mask: u8) -> Option<&Sprite> {
        self.laid
            .get(kind as usize)
            .and_then(|art| art.sprites.get(mask))
    }

    /// The loaded open-space ledge image for a side mask (1-15), if any.
    pub fn ledge_sprite(&self, mask: u8) -> Option<&Sprite> {
        self.ledges.get(mask)
    }

    /// A subfloor kind's images or the ledges, each by side mask.
    pub(super) fn mask_set(&self, slot: SpriteSlot) -> Option<(&MaskSprites, u8)> {
        match slot {
            SpriteSlot::Laid(kind, mask) => {
                self.laid.get(kind as usize).map(|art| (&art.sprites, mask))
            }
            SpriteSlot::Ledge(mask) => Some((&self.ledges, mask)),
            SpriteSlot::Tile(..) => None,
        }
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
    /// - What is laid on the subfloor and shows there
    ///   ([`crate::render::snapshot::LaidView::shown_at`]) is listed in
    ///   [`TileLook::laid`], drawn over the tile ([`Self::laid_slots`]).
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
        self.tile_look_turned(snapshot, tx, ty, unpowered, 0)
    }

    /// [`Self::tile_look`] for a tile drawn `turns` quarter turns
    /// (clockwise) from its grid's own frame: its heading and its cable and
    /// ledge connections turned that way, so the image shows the way the
    /// tile really faces once drawn upright along its dock tree's up.
    pub fn tile_look_turned(
        &self,
        snapshot: &RenderSnapshot,
        tx: u32,
        ty: u32,
        unpowered: &HashSet<(u32, u32)>,
        turns: u8,
    ) -> TileLook {
        let idx = (ty as usize) * (snapshot.width as usize) + (tx as usize);
        let kind = snapshot.tiles.get(idx).copied().unwrap_or(TileKind::Floor);
        let state = snapshot.tile_states.get(idx).and_then(|s| *s);

        // Light level; lighting off (F6) draws every tile at level 15, and
        // levels below the drawn one darker.
        let level = drawn_level(snapshot, idx);
        let band = tile_overlay_band(
            snapshot.atmos_overlay,
            kind,
            state,
            snapshot.atmos.pressure_pa.get(idx).copied().unwrap_or(0),
            snapshot.atmos.temperature_ck.get(idx).copied().unwrap_or(0),
        );
        let level = if band.is_some() { MAX_LEVEL } else { level };

        // A room seen from above through Space shows only its roof.
        if snapshot.roof_at(idx) {
            let source = match &self.tile_sprites[TileVisual::Roof.index()] {
                Some(images) => TileSource::Sprite(SpriteSlot::Tile(
                    TileVisual::Roof,
                    images.pick(Heading::default()).image,
                )),
                None => TileSource::Style(self.roof_style),
            };
            return TileLook {
                source,
                level: drawn_level(snapshot, idx),
                band: None,
                dim: false,
                flip_x: false,
                laid: SubfloorSet::EMPTY,
            };
        }

        // Space over a level that is drawn shows that level, and draws
        // nothing of its own.
        if kind == TileKind::Space && snapshot.sees_below(idx) {
            return TileLook {
                source: TileSource::Nothing,
                level,
                band,
                dim: false,
                flip_x: false,
                laid: SubfloorSet::EMPTY,
            };
        }

        // An open tile over a level that is drawn shows that level: only
        // its ledges are drawn, or nothing.
        if kind == TileKind::Open && snapshot.sees_below(idx) {
            let mask = turn_mask(ledge_mask(snapshot, tx, ty), turns);
            let source = if self.ledges.get(mask).is_some() {
                TileSource::Sprite(SpriteSlot::Ledge(mask))
            } else {
                TileSource::Nothing
            };
            return TileLook {
                source,
                level,
                band,
                dim: false,
                flip_x: false,
                laid: SubfloorSet::EMPTY,
            };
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
            let pick = images.pick(snapshot.heading_at(tx, ty).turned(turns));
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
            laid: snapshot.laid.shown_at(idx),
        }
    }

    /// The images drawn over tile `(tx, ty)` for what `look` shows laid on
    /// its subfloor, in kind order: each kind's image for the sides it
    /// runs to ([`laid_mask`]), turned `turns` quarter turns like the tile.
    /// A kind whose image is not loaded is left out.
    pub fn laid_slots<'a>(
        &'a self,
        snapshot: &'a RenderSnapshot,
        tx: u32,
        ty: u32,
        look: &TileLook,
        turns: u8,
    ) -> impl Iterator<Item = SpriteSlot> + 'a {
        look.laid.kinds().filter_map(move |kind| {
            let art = self.laid.get(kind as usize)?;
            let mask = turn_mask(laid_mask(snapshot, kind, &art.joins, tx, ty), turns);
            art.sprites.get(mask)?;
            Some(SpriteSlot::Laid(kind, mask))
        })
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
    ///
    /// No pass draws a tile hidden under a floor of the level above
    /// ([`RenderSnapshot::drawn_at`]) or one that draws nothing.
    pub fn wants(self, snapshot: &RenderSnapshot, tx: u32, ty: u32, look: &TileLook) -> bool {
        let idx = ty as usize * snapshot.width as usize + tx as usize;
        if !snapshot.drawn_at(idx) || look.source == TileSource::Nothing {
            return false;
        }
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
    /// The image of a kind laid on the subfloor, for a side mask.
    Laid(SubfloorKind, u8),
    /// The open-space ledge overlay for a side mask.
    Ledge(u8),
}

/// What a tile is drawn from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileSource {
    /// A loaded sprite.
    Sprite(SpriteSlot),
    /// A colour style (no sprite is loaded for it).
    Style(TileStyle),
    /// Nothing: an open tile showing the level below, with no ledges.
    Nothing,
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
    /// What is laid on the tile's subfloor and shows, drawn over it.
    pub laid: SubfloorSet,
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
