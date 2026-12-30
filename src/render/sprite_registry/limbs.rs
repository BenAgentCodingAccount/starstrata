//! The pictures of people who have lost a limb or had one made
//! (docs/design/organs.md). Whoever has all their own is one picture, as
//! before; anyone else is drawn as a trunk (`<character>_trunk`) with each
//! limb they have laid on it: the `worn_sprite` of its item kind, one per
//! side ([`SIDES`]). Ids follow the paint's: every character's trunk, then
//! two for each item kind.

use super::{SpriteEntry, SpriteRegistry, SpriteShape};
use crate::game::heading::{HeadingDef, UsedFrom};
use crate::render::snapshot::SpriteId;

/// What a character's picture's key gets for them without limbs.
const TRUNK: &str = "_trunk";

/// What a limb's picture's key gets for the left and the right one.
const SIDES: [&str; 2] = ["_l", "_r"];

impl<'a> SpriteRegistry<'a> {
    fn first_trunk(&self) -> SpriteId {
        self.first_paint() + 1 + self.defs.paint.patterns.len() as SpriteId
    }

    fn first_limb(&self) -> SpriteId {
        self.first_trunk() + self.defs.characters.len() as SpriteId
    }

    pub(super) fn first_shaped(&self) -> SpriteId {
        self.first_limb() + 2 * self.defs.items.len() as SpriteId
    }

    /// The character drawn as `body`, without arms and legs.
    pub fn trunk(&self, body: SpriteId) -> Option<SpriteId> {
        let i = body.checked_sub(1)?;
        (i < self.defs.characters.len() as SpriteId).then(|| self.first_trunk() + i)
    }

    /// The limb of item kind `kind` on one side of a body.
    pub fn limb(&self, kind: u16, right: bool) -> Option<SpriteId> {
        let i = self.defs.items.iter().position(|d| d.id == kind)?;
        let def = &self.defs.items[i];
        let drawn = def.organ.is_some() && !def.worn_sprite.is_empty();
        drawn.then(|| self.first_limb() + (2 * i + usize::from(right)) as SpriteId)
    }

    pub(super) fn push_limb_entries(&self, out: &mut Vec<SpriteEntry<'a>>) {
        let defs = self.defs;
        let entry = |id, key, suffix| SpriteEntry {
            id,
            key,
            suffix,
            shape: SpriteShape::Character,
            heading: HeadingDef {
                oriented: true,
                sprite_per_heading: true,
                used_from: UsedFrom::Any,
                mirror_west: true,
            },
            fallback: None,
            label: None,
            ghost: false,
        };
        for (i, d) in defs.characters.iter().enumerate() {
            out.push(entry(self.first_trunk() + i as SpriteId, &d.sprite, TRUNK));
        }
        for d in defs.items.iter().filter(|d| d.organ.is_some()) {
            for (right, suffix) in [false, true].into_iter().zip(SIDES) {
                let id = self.limb(d.id, right);
                out.extend(id.map(|id| entry(id, d.worn_sprite.as_str(), suffix)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Defs;

    #[test]
    fn every_limb_has_a_picture_for_each_side() {
        use crate::game::medical::OrganKind;
        let defs = Defs::builtin();
        let reg = SpriteRegistry::new(defs);
        let entries = reg.entries();
        let limbs = defs.items.iter().filter(|d| {
            let kind = d.organ.as_ref().map(|o| o.kind);
            matches!(kind, Some(OrganKind::Arm | OrganKind::Leg))
        });
        let mut seen = 0;
        for d in limbs {
            for right in [false, true] {
                let id = reg.limb(d.id, right).expect(&d.name);
                let mut found = entries.iter().filter(|e| e.id == id);
                let e = found.next().expect("an entry");
                assert_eq!(e.suffix, SIDES[usize::from(right)]);
                assert!(found.next().is_none(), "{} shares its id", d.name);
            }
            seen += 1;
        }
        assert_eq!(seen, 6);
    }
}
