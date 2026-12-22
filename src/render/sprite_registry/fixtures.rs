//! The sprites of wall fixtures (wall lights): each fixture kind's picture
//! lit and dark (`sprite` in fixtures.ron, plus [`DARK_SUFFIX`]). Their
//! ids follow the gear's: every kind's lit id, then its dark id, so the
//! same `Defs` give the same ids with nothing stored.
//!
//! A fixture is drawn on the tile in front of its wall, one tile big, per
//! heading it shines toward: `<key>_s.png` (wall to the north), `_n` and
//! `_e`, west the east image mirrored. The dark picture falls back to the
//! lit one.

use super::{SpriteEntry, SpriteRegistry, SpriteShape};
use crate::game::heading::{HeadingDef, UsedFrom};
use crate::game::world::FixtureKind;
use crate::render::snapshot::SpriteId;

/// What a fixture's key gets for its dark picture (unpowered or switched
/// off): `entities/fixtures/wall_light_off_s.png`.
pub const DARK_SUFFIX: &str = "_off";

/// Fixtures are drawn per heading, west mirrored.
pub(super) const FIXTURE_HEADING: HeadingDef = HeadingDef {
    oriented: true,
    sprite_per_heading: true,
    used_from: UsedFrom::Any,
    mirror_west: true,
};

impl<'a> SpriteRegistry<'a> {
    pub(super) fn first_effect(&self) -> SpriteId {
        self.first_fixture() + 2 * self.defs.fixtures.len() as SpriteId
    }

    /// The sprite a fixture of `kind` is drawn with, `lit` or dark. `None`
    /// when its def names no picture.
    pub fn fixture(&self, kind: FixtureKind, lit: bool) -> Option<SpriteId> {
        let i = self.defs.fixtures.iter().position(|d| d.kind == kind)?;
        if self.defs.fixtures[i].sprite.is_empty() {
            return None;
        }
        let n = self.defs.fixtures.len();
        Some(self.first_fixture() + (if lit { i } else { n + i }) as SpriteId)
    }

    /// Push every fixture kind's lit then dark entries (empty keys are
    /// dropped by the caller).
    pub(super) fn push_fixture_entries(&self, out: &mut Vec<SpriteEntry<'a>>) {
        let defs = self.defs;
        let n = defs.fixtures.len();
        for (dark, suffix) in [(false, ""), (true, DARK_SUFFIX)] {
            for (i, d) in defs.fixtures.iter().enumerate() {
                let lit_id = self.first_fixture() + i as SpriteId;
                out.push(SpriteEntry {
                    id: if dark { lit_id + n as SpriteId } else { lit_id },
                    key: &d.sprite,
                    suffix,
                    shape: SpriteShape::OneTile,
                    heading: FIXTURE_HEADING,
                    fallback: dark.then_some(lit_id),
                    label: None,
                    ghost: false,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::game::world::FixtureKind;
    use crate::game::Defs;
    use crate::render::sprite_registry::SpriteRegistry;

    #[test]
    fn a_wall_light_has_a_lit_and_a_dark_picture_before_the_effects() {
        let reg = SpriteRegistry::new(Defs::builtin());
        let entries = reg.entries();
        let lit = reg.fixture(FixtureKind::WallLight, true).unwrap();
        let dark = reg.fixture(FixtureKind::WallLight, false).unwrap();
        let entry = |id| entries.iter().find(|e| e.id == id).expect("entry");
        assert_eq!(entry(lit).file(), "entities/fixtures/wall_light.png");
        assert_eq!(entry(dark).file(), "entities/fixtures/wall_light_off.png");
        assert_eq!(entry(dark).fallback, Some(lit));
        assert!(dark < reg.first_effect(), "only the effects come after");
    }
}
