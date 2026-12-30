//! Tiles drawn joined to their neighbours: a wall runs on into the wall,
//! door or window beside it, rock into rock, a roof into the roof beside it.
//! Such a visual has a folder of 16 images named after its picture
//! (`tiles/wall/wall_ew.png` beside `tiles/wall.png`), one for each set of
//! sides it runs on to. Which it is follows from the folder alone: a visual
//! without one draws its single picture everywhere.

use super::*;

/// What a tile kind joins: every kind of the same group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JoinGroup {
    /// The hull: walls, windows, doors, all that shuts a room in.
    Hull,
    /// Rock, and what veins run in it.
    Rock,
}

/// The group of each tile kind, by `TileKind as usize`; `None` joins
/// nothing.
#[derive(Debug, Clone)]
pub(super) struct Joins([Option<JoinGroup>; TileKind::ALL.len()]);

impl Joins {
    /// The table from `defs`.
    pub(super) fn of(defs: &Defs) -> Self {
        Self(TileKind::ALL.map(|kind| {
            let def = defs.tile(kind);
            if def.room == RoomPart::Bound {
                Some(JoinGroup::Hull)
            } else if !def.ores.is_empty() {
                Some(JoinGroup::Rock)
            } else {
                None
            }
        }))
    }
}

/// Whether what has sides `mask` runs north and south, so its doors and
/// windows face east and west. Alone, or at a corner of three, it runs
/// east and west.
pub fn runs_upright(mask: u8) -> bool {
    mask & 0b0101 != 0 && mask & 0b1010 != 0b1010
}

impl TilemapRenderer {
    /// The sides tile `(tx, ty)` runs on to: those whose neighbour is of
    /// its group.
    pub(super) fn join_mask(&self, snapshot: &RenderSnapshot, tx: u32, ty: u32) -> u8 {
        let group = |idx: usize| {
            let kind = snapshot.tiles.get(idx)?;
            self.joins.0[*kind as usize]
        };
        match group(ty as usize * snapshot.width as usize + tx as usize) {
            None => 0,
            own => {
                let mask = side_mask(snapshot, tx, ty, |idx| group(idx) == own);
                self.flush_sides(snapshot, (tx, ty), mask)
            }
        }
    }

    /// `mask` without the sides on which a tile that fills its square
    /// meets one that is not solid all along there.
    fn flush_sides(&self, snapshot: &RenderSnapshot, (tx, ty): (u32, u32), mask: u8) -> u8 {
        let idx = ty as usize * snapshot.width as usize + tx as usize;
        if snapshot.shapes.is_empty() || snapshot.shape_at(idx).is_some() {
            return mask;
        }
        // A side that is not in `mask` may be off the map.
        let open = |side: u8, beside: usize, heading| {
            mask & side != 0
                && snapshot
                    .shape_at(beside)
                    .is_some_and(|s| !s.is_flush(heading))
        };
        let width = snapshot.width as usize;
        let sides = [
            (1, idx.wrapping_sub(width), Heading::S),
            (2, idx + 1, Heading::W),
            (4, idx + width, Heading::N),
            (8, idx.wrapping_sub(1), Heading::E),
        ];
        let open = sides
            .into_iter()
            .filter(|&(side, beside, h)| open(side, beside, h));
        mask & !open.map(|(side, ..)| side).sum::<u8>()
    }

    /// The image `visual` draws when it runs on to the sides `mask`, if it
    /// has joined images.
    pub(super) fn joined_slot(&self, visual: TileVisual, mask: u8) -> Option<SpriteSlot> {
        self.joined[visual.index()].get(mask)?;
        Some(SpriteSlot::Joined(visual, mask))
    }

    /// Whether `visual` has joined images.
    pub(super) fn is_joined(&self, visual: TileVisual) -> bool {
        self.joined[visual.index()].get(0).is_some()
    }

    /// The joined images of a tile visual (maybe none).
    pub fn joined_images(&self, visual: TileVisual) -> &MaskSprites {
        &self.joined[visual.index()]
    }

    /// What the roof over tile `(tx, ty)` looks like: a plate, or at the
    /// edge of the roof the top of the window, door or airlock there. What
    /// is further in stays hidden.
    pub(super) fn roof_source(
        &self,
        snapshot: &RenderSnapshot,
        tx: u32,
        ty: u32,
        turns: u8,
    ) -> TileSource {
        let mask = side_mask(snapshot, tx, ty, |idx| snapshot.roof_at(idx));
        let idx = ty as usize * snapshot.width as usize + tx as usize;
        let visual = match snapshot.tiles.get(idx) {
            Some(&kind) if mask != 15 => TileVisual::roof_over(kind),
            _ => TileVisual::Roof,
        };
        let mask = turn_mask(mask, turns);
        let joined = self
            .joined_slot(visual, mask)
            .or_else(|| self.joined_slot(TileVisual::Roof, mask));
        match (joined, &self.tile_sprites[TileVisual::Roof.index()]) {
            (Some(slot), _) => TileSource::Sprite(slot),
            (None, Some(images)) => TileSource::Sprite(SpriteSlot::Tile(
                TileVisual::Roof,
                images.pick(Heading::default()).image,
            )),
            (None, None) => TileSource::Style(self.roof_style),
        }
    }
}
