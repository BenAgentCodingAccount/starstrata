//! The sprites of what hangs on walls (lights, screens, signs): each
//! fixture kind's picture for each [`FixtureLook`] (`sprite` in
//! fixtures.ron, plus the look's suffix). Their ids follow the gear's:
//! every kind's lit id, then every kind's dark id and so on, so the same
//! `Defs` give the same ids with nothing stored.
//!
//! A fixture is drawn on the tile in front of its wall, one tile big, per
//! heading it shines toward: `<key>_s.png` (wall to the north), `_n` and
//! `_e`, west the east image mirrored. The dark picture falls back to the
//! lit one.

use super::{SpriteEntry, SpriteRegistry, SpriteShape};
use crate::game::defs::FixtureDef;
use crate::game::heading::{HeadingDef, UsedFrom};
use crate::game::world::FixtureKind;
use crate::render::snapshot::SpriteId;

/// What a fixture's key gets for its dark picture (unpowered or switched
/// off): `entities/fixtures/wall_light_off_s.png`.
pub const DARK_SUFFIX: &str = "_off";

/// How a fixture is just now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixtureLook {
    /// Working, or with nothing to work.
    Lit,
    /// Without power, or switched off.
    Dark,
    /// A status strip ([`FixtureDef::status`]) with something to see to.
    Alert,
    /// The same with something badly wrong.
    Alarm,
}

impl FixtureLook {
    /// Each, with what a fixture's key gets for its picture.
    const ALL: [(Self, &'static str); 4] = [
        (Self::Lit, ""),
        (Self::Dark, DARK_SUFFIX),
        (Self::Alert, "_alert"),
        (Self::Alarm, "_alarm"),
    ];

    /// Whether `def` has a picture of its own for it.
    fn has(self, def: &FixtureDef) -> bool {
        match self {
            Self::Lit => true,
            Self::Dark => def.is_powered(),
            Self::Alert | Self::Alarm => def.status,
        }
    }
}

/// Fixtures are drawn per heading, west mirrored.
pub(super) const FIXTURE_HEADING: HeadingDef = HeadingDef {
    oriented: true,
    sprite_per_heading: true,
    used_from: UsedFrom::Any,
    mirror_west: true,
};

impl<'a> SpriteRegistry<'a> {
    pub(super) fn first_effect(&self) -> SpriteId {
        self.first_fixture() + (FixtureLook::ALL.len() * self.defs.fixtures.len()) as SpriteId
    }

    /// The sprite a fixture of `kind` is drawn with as it `look`s: lit
    /// where it has no other. `None` when its def names no picture.
    pub fn fixture(&self, kind: FixtureKind, look: FixtureLook) -> Option<SpriteId> {
        let i = self.defs.fixtures.iter().position(|d| d.kind == kind)?;
        let def = &self.defs.fixtures[i];
        if def.sprite.is_empty() {
            return None;
        }
        let row = if look.has(def) { look as usize } else { 0 };
        Some(self.first_fixture() + (row * self.defs.fixtures.len() + i) as SpriteId)
    }

    /// Push every fixture kind's entries, one look after the other (empty
    /// keys are dropped by the caller).
    pub(super) fn push_fixture_entries(&self, out: &mut Vec<SpriteEntry<'a>>) {
        let defs = self.defs;
        for (look, suffix) in FixtureLook::ALL {
            for d in defs.fixtures.iter().filter(|d| look.has(d)) {
                let Some(id) = self.fixture(d.kind, look) else {
                    continue;
                };
                let lit = self.fixture(d.kind, FixtureLook::Lit);
                out.push(SpriteEntry {
                    id,
                    key: &d.sprite,
                    suffix,
                    shape: SpriteShape::OneTile,
                    heading: FIXTURE_HEADING,
                    fallback: lit.filter(|&lit| lit != id),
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
    use crate::render::sprite_registry::{FixtureLook, SpriteRegistry};

    #[test]
    fn only_what_has_more_looks_than_one_has_more_pictures() {
        let defs = Defs::builtin();
        let reg = SpriteRegistry::new(defs);
        for def in &defs.fixtures {
            let picture = |look| reg.fixture(def.kind, look).expect("a picture");
            let lit = picture(FixtureLook::Lit);
            assert_eq!(picture(FixtureLook::Dark) != lit, def.is_powered());
            assert_eq!(picture(FixtureLook::Alarm) != lit, def.status);
        }
    }

    #[test]
    fn a_wall_light_has_a_lit_and_a_dark_picture_before_the_effects() {
        let reg = SpriteRegistry::new(Defs::builtin());
        let entries = reg.entries();
        let lit = reg
            .fixture(FixtureKind::WALL_LIGHT, FixtureLook::Lit)
            .unwrap();
        let dark = reg
            .fixture(FixtureKind::WALL_LIGHT, FixtureLook::Dark)
            .unwrap();
        let entry = |id| entries.iter().find(|e| e.id == id).expect("entry");
        assert_eq!(entry(lit).file(), "entities/fixtures/wall_light.png");
        assert_eq!(entry(dark).file(), "entities/fixtures/wall_light_off.png");
        assert_eq!(entry(dark).fallback, Some(lit));
        assert!(dark < reg.first_effect(), "only the effects come after");
    }
}
