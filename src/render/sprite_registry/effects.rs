//! The pictures of what shots do to things (`crate::render::shots`): holes,
//! scorches, blood, sparks and dust; and of flames
//! (`crate::render::flames`); and the head of a laser turret
//! (`crate::render::turret_heads`). They belong to no kind in the defs, so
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
    /// Flames, one loop of six pictures.
    Flame0,
    Flame1,
    Flame2,
    Flame3,
    Flame4,
    Flame5,
    /// The turning head of a laser turret, pointing east.
    TurretHead,
}

impl Effect {
    /// Every effect, in id order.
    pub const ALL: [Effect; 12] = [
        Effect::BulletHole,
        Effect::Scorch,
        Effect::Blood,
        Effect::Sparks,
        Effect::Dust,
        Effect::Flame0,
        Effect::Flame1,
        Effect::Flame2,
        Effect::Flame3,
        Effect::Flame4,
        Effect::Flame5,
        Effect::TurretHead,
    ];

    /// The flames' pictures, in the order they show.
    pub const FLAMES: [Effect; 6] = [
        Effect::Flame0,
        Effect::Flame1,
        Effect::Flame2,
        Effect::Flame3,
        Effect::Flame4,
        Effect::Flame5,
    ];

    /// Its picture under `assets/sprites/`, without the extension.
    pub fn key(self) -> &'static str {
        match self {
            Effect::BulletHole => "entities/effects/bullet_hole",
            Effect::Scorch => "entities/effects/scorch",
            Effect::Blood => "entities/effects/blood_spatter",
            Effect::Sparks => "entities/effects/sparks",
            Effect::Dust => "entities/effects/dust_puff",
            Effect::Flame0 => "entities/effects/flame_0",
            Effect::Flame1 => "entities/effects/flame_1",
            Effect::Flame2 => "entities/effects/flame_2",
            Effect::Flame3 => "entities/effects/flame_3",
            Effect::Flame4 => "entities/effects/flame_4",
            Effect::Flame5 => "entities/effects/flame_5",
            Effect::TurretHead => "entities/effects/laser_turret_head",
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
            ghost: false,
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
