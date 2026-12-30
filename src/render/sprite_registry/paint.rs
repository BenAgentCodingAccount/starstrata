//! Floor paint's pictures (`paint.ron`): a whole painted plate, then each
//! pattern, the letters and each emblem; and the pictures that screens show
//! (`displays.ron`). Their ids follow the blueprints'.

use super::{SpriteEntry, SpriteRegistry, SpriteShape};
use crate::game::defs::{EmblemId, PaintPatternId, PictureId};
use crate::game::heading::HeadingDef;
use crate::game::world::LETTERS;
use crate::render::snapshot::SpriteId;

/// A plate painted all over.
const PLATE: &str = "tiles/paint/plate";

/// All the letters, each one plate wide and two high.
const LETTER_SHEET: &str = "tiles/paint/letters";

/// How many letters to a row of the sheet (`ROW` in `art/draw/emblems.py`).
const LETTER_ROW: u8 = 23;

/// The rows of letters.
const LETTER_ROWS: u8 = (LETTERS.len() as u8).div_ceil(LETTER_ROW);

/// How many plates across and down a screen's picture is drawn for.
const PICTURE: (u8, u8) = (4, 2);

impl<'a> SpriteRegistry<'a> {
    /// A floor plate painted all over, to draw in its colour.
    pub fn painted_plate(&self) -> SpriteId {
        self.first_paint()
    }

    /// The picture of pattern `id`, to draw in its colour.
    pub fn paint_pattern(&self, id: PaintPatternId) -> Option<SpriteId> {
        let patterns = &self.defs.paint.patterns;
        let i = patterns.iter().position(|d| d.id == id)?;
        Some(self.first_paint() + 1 + i as SpriteId)
    }

    /// The sheet of letters, and how many cells across and down it has:
    /// each is one letter.
    pub fn letter_sheet(&self) -> (SpriteId, (u8, u8)) {
        let id = self.first_paint() + 1 + self.defs.paint.patterns.len() as SpriteId;
        (id, (LETTER_ROW, LETTER_ROWS))
    }

    /// The cell of `letter` on the sheet; `None` for a gap.
    pub fn letter_cell(letter: u8) -> Option<(u8, u8)> {
        let i = LETTERS.iter().position(|&l| l == letter)? as u8;
        Some((i % LETTER_ROW, i / LETTER_ROW))
    }

    fn first_emblem(&self) -> SpriteId {
        self.letter_sheet().0 + 1
    }

    /// The picture of emblem `id`, to draw in its colour.
    pub fn emblem(&self, id: EmblemId) -> Option<SpriteId> {
        let i = self.defs.paint.emblems.iter().position(|d| d.id == id)?;
        Some(self.first_emblem() + i as SpriteId)
    }

    fn first_picture(&self) -> SpriteId {
        self.first_emblem() + self.defs.paint.emblems.len() as SpriteId
    }

    /// The picture `id` that a screen shows.
    pub fn screen_picture(&self, id: PictureId) -> Option<SpriteId> {
        let i = self
            .defs
            .displays
            .pictures
            .iter()
            .position(|d| d.id == id)?;
        Some(self.first_picture() + i as SpriteId)
    }

    pub(super) fn after_paint(&self) -> SpriteId {
        self.first_picture() + self.defs.displays.pictures.len() as SpriteId
    }

    /// Push every paint picture's entry, in id order.
    pub(super) fn push_paint_entries(&self, out: &mut Vec<SpriteEntry<'a>>) {
        let patterns = self.defs.paint.patterns.iter();
        let all = patterns.map(|d| (d.sprite.as_str(), d.turns));
        out.extend(
            std::iter::once((PLATE, false))
                .chain(all)
                .zip(self.first_paint()..)
                .map(|((key, turns), id)| SpriteEntry {
                    id,
                    key,
                    suffix: "",
                    shape: SpriteShape::OneTile,
                    // A corner's west is no mirrored east.
                    heading: HeadingDef {
                        sprite_per_heading: turns,
                        mirror_west: false,
                        ..HeadingDef::default()
                    },
                    fallback: None,
                    label: None,
                    ghost: false,
                }),
        );
        let whole = |id, key, (w, h)| SpriteEntry {
            id,
            key,
            suffix: "",
            shape: SpriteShape::Footprint(w, h),
            heading: HeadingDef::default(),
            fallback: None,
            label: None,
            ghost: false,
        };
        let (sheet, (across, down)) = self.letter_sheet();
        out.push(whole(sheet, LETTER_SHEET, (across, 2 * down)));
        let emblems = self.defs.paint.emblems.iter().zip(self.first_emblem()..);
        out.extend(emblems.map(|(d, id)| whole(id, &d.sprite, d.size)));
        let pictures = self.defs.displays.pictures.iter();
        let pictures = pictures.zip(self.first_picture()..);
        out.extend(pictures.map(|(d, id)| whole(id, &d.sprite, PICTURE)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Defs;

    #[test]
    fn the_plate_and_each_pattern_have_their_own_picture() {
        let defs = Defs::builtin();
        let reg = SpriteRegistry::new(defs);
        let entries = reg.entries();
        let key = |id| {
            let mut found = entries.iter().filter(|e| e.id == id);
            let key = found.next().expect("an entry").key;
            assert!(found.next().is_none(), "{key} shares its id");
            key
        };
        assert_eq!(key(reg.painted_plate()), PLATE);
        for pattern in &defs.paint.patterns {
            assert_eq!(key(reg.paint_pattern(pattern.id).unwrap()), pattern.sprite);
        }
        assert_eq!(reg.paint_pattern(PaintPatternId(u16::MAX)), None);
        assert_eq!(key(reg.letter_sheet().0), LETTER_SHEET);
        for emblem in &defs.paint.emblems {
            assert_eq!(key(reg.emblem(emblem.id).unwrap()), emblem.sprite);
        }
        for picture in &defs.displays.pictures {
            assert_eq!(key(reg.screen_picture(picture.id).unwrap()), picture.sprite);
        }
    }
}
