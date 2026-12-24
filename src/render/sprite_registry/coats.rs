//! The pictures laid over a tile's own: a window's glass and the damage of
//! every stage (`docs/design/damage-and-materials.md`). Their ids follow
//! the map icons'.

use super::{Effect, MapIcon, SpriteEntry, SpriteRegistry, SpriteShape};
use crate::game::defs::DamageArt;
use crate::game::heading::HeadingDef;
use crate::game::structure_damage::DamageStage;
use crate::render::snapshot::SpriteId;

/// Every picture, in id order.
const KEYS: [&str; 11] = [
    "tiles/window_glass",
    "tiles/window_broken_glass",
    "tiles/damage/glass_light",
    "tiles/damage/glass_medium",
    "tiles/damage/glass_heavy",
    "tiles/damage/structure_light",
    "tiles/damage/structure_medium",
    "tiles/damage/structure_heavy",
    "tiles/damage/machine_light",
    "tiles/damage/machine_medium",
    "tiles/damage/machine_heavy",
];

impl<'a> SpriteRegistry<'a> {
    fn first_coat(&self) -> SpriteId {
        self.first_effect() + (Effect::ALL.len() + MapIcon::ALL.len()) as SpriteId
    }

    pub(super) fn first_ghost(&self) -> SpriteId {
        self.first_coat() + KEYS.len() as SpriteId
    }

    /// A window's glass, drawn in its material's colour.
    pub fn glass(&self) -> SpriteId {
        self.first_coat()
    }

    /// What is left of a broken window's glass.
    pub fn jagged_glass(&self) -> SpriteId {
        self.first_coat() + 1
    }

    /// The picture of damage at `stage` from the set `art`, if it has one.
    pub fn damage(&self, art: DamageArt, stage: DamageStage) -> Option<SpriteId> {
        let set = match art {
            DamageArt::None => return None,
            DamageArt::Glass => 2,
            DamageArt::Structure => 5,
            DamageArt::Machine => 8,
        };
        Some(self.first_coat() + set + stage as SpriteId)
    }

    /// Push every coat's entry, in id order.
    pub(super) fn push_coat_entries(&self, out: &mut Vec<SpriteEntry<'a>>) {
        out.extend(
            KEYS.iter()
                .zip(self.first_coat()..)
                .map(|(key, id)| SpriteEntry {
                    id,
                    key,
                    suffix: "",
                    shape: SpriteShape::OneTile,
                    // Glass and its cracks have an `_e` picture too, for a
                    // window seen from the side.
                    heading: HeadingDef {
                        sprite_per_heading: true,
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
    fn each_set_and_stage_has_its_own_picture() {
        let reg = SpriteRegistry::new(Defs::builtin());
        let entries = reg.entries();
        let key = |id| {
            let mut found = entries.iter().filter(|e| e.id == id);
            let key = found.next().expect("an entry").key;
            assert!(found.next().is_none(), "{key} shares its id");
            key
        };
        assert_eq!(key(reg.glass()), "tiles/window_glass");
        assert_eq!(key(reg.jagged_glass()), "tiles/window_broken_glass");
        let sets = [
            (DamageArt::Glass, "glass"),
            (DamageArt::Structure, "structure"),
            (DamageArt::Machine, "machine"),
        ];
        for (art, set) in sets {
            for (stage, name) in DamageStage::ALL
                .into_iter()
                .zip(["light", "medium", "heavy"])
            {
                let id = reg.damage(art, stage).expect("a picture");
                assert_eq!(key(id), format!("tiles/damage/{set}_{name}"));
            }
        }
        assert_eq!(reg.damage(DamageArt::None, DamageStage::Light), None);
    }
}
