//! The pictures of what shots do to things (`crate::render::shots`): holes,
//! scorches, blood, sparks and dust. They belong to no kind in the defs, so
//! their keys are here. Their ids follow the fixtures'.

use super::{SpriteEntry, SpriteRegistry, SpriteShape};
use crate::game::heading::HeadingDef;
use crate::render::snapshot::SpriteId;

/// A picture of an effect, one tile big with the effect in its middle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// A hole in a wall.
    BulletHole,
    /// A burn on a wall.
    Scorch,
    /// Blood on the floor, its drops flung east.
    Blood,
    /// Sparks flying off a hit.
    Sparks,
    /// Dust flying off a hit.
    Dust,
}

impl Effect {
    /// Every effect, in id order.
    pub const ALL: [Effect; 5] = [
        Effect::BulletHole,
        Effect::Scorch,
        Effect::Blood,
        Effect::Sparks,
        Effect::Dust,
    ];

    /// Its picture under `assets/sprites/`, without the extension.
    pub fn key(self) -> &'static str {
        match self {
            Effect::BulletHole => "entities/effects/bullet_hole",
            Effect::Scorch => "entities/effects/scorch",
            Effect::Blood => "entities/effects/blood_spatter",
            Effect::Sparks => "entities/effects/sparks",
            Effect::Dust => "entities/effects/dust_puff",
        }
    }
}

impl<'a> SpriteRegistry<'a> {
    /// The sprite of `effect`.
    pub fn effect(&self, effect: Effect) -> SpriteId {
        self.first_effect() + effect as SpriteId
    }

    /// Push every effect's entry, in id order.
    pub(super) fn push_effect_entries(&self, out: &mut Vec<SpriteEntry<'a>>) {
        out.extend(Effect::ALL.into_iter().map(|effect| SpriteEntry {
            id: self.effect(effect),
            key: effect.key(),
            suffix: "",
            shape: SpriteShape::OneTile,
            heading: HeadingDef::default(),
            fallback: None,
            label: None,
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Defs;

    #[test]
    fn each_effect_has_its_own_entry() {
        let reg = SpriteRegistry::new(Defs::builtin());
        let entries = reg.entries();
        for effect in Effect::ALL {
            let mut found = entries.iter().filter(|e| e.id == reg.effect(effect));
            assert_eq!(found.next().map(|e| e.key), Some(effect.key()));
            assert!(found.next().is_none(), "{effect:?} shares its id");
        }
    }
}
