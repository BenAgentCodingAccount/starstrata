//! Floor paint's pictures (`paint.ron`): a whole painted plate, then each
//! pattern. Their ids follow the blueprints'.

use super::{SpriteEntry, SpriteRegistry, SpriteShape};
use crate::game::defs::PaintPatternId;
use crate::game::heading::HeadingDef;
use crate::render::snapshot::SpriteId;

/// A plate painted all over.
const PLATE: &str = "tiles/paint/plate";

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
    }
}
