//! The sprites of gear on a character: each item kind's worn picture
//! (`worn_sprite` in items.ron) and its held picture, one per hand
//! (`held_sprite` plus [`HELD_SUFFIX`]), and for a gun one with both hands
//! on it ([`WIELDED_SUFFIX`]). Their ids follow the decorations': every
//! item's worn id, then every item's left, right and wielded held ids, so
//! the same `Defs` give the same ids with nothing stored.
//!
//! Gear is drawn over the body in the order of `layers.ron`
//! (`crate::render::snapshot::SpriteLayers`), sized and anchored as a
//! character, and per heading like one: `<key>_s.png`, `_n` and `_e`, west
//! the east image mirrored. A picture whose file is missing is not drawn
//! (its layer is skipped); loading warns about it once.

use super::{SpriteEntry, SpriteRegistry, SpriteShape};
use crate::game::equipment::{EquipSlot, Hand};
use crate::game::heading::{HeadingDef, UsedFrom};
use crate::render::snapshot::SpriteId;

/// What a held picture's key gets before its heading suffix, by hand: a
/// `held_sprite: "entities/held/wrench"` loads
/// `entities/held/wrench_l_{s,n,e}.png` for the left hand and
/// `entities/held/wrench_r_{s,n,e}.png` for the right.
pub const HELD_SUFFIX: [&str; 2] = ["_l", "_r"];

/// What a gun's held picture's key gets when both hands are on it.
pub const WIELDED_SUFFIX: &str = "_w";

/// How many held ids each item has: one per hand and the wielded one.
const HELD_IDS: usize = HELD_SUFFIX.len() + 1;

/// Gear is drawn per heading, west mirrored, as characters are.
const GEAR_HEADING: HeadingDef = HeadingDef {
    oriented: true,
    sprite_per_heading: true,
    used_from: UsedFrom::Any,
    mirror_west: true,
};

/// [`HELD_SUFFIX`]'s index for `hand`.
const fn hand_index(hand: Hand) -> usize {
    match hand {
        Hand::Left => 0,
        Hand::Right => 1,
    }
}

impl<'a> SpriteRegistry<'a> {
    fn first_worn(&self) -> SpriteId {
        self.first_decoration() + self.defs.decorations.len() as SpriteId
    }

    pub(super) fn first_held(&self) -> SpriteId {
        self.first_worn() + self.defs.items.len() as SpriteId
    }

    pub(super) fn first_fixture(&self) -> SpriteId {
        self.first_held() + (HELD_IDS * self.defs.items.len()) as SpriteId
    }

    /// The id of item number `i`'s held picture `which`: by
    /// [`HELD_SUFFIX`]'s index, or past it the wielded one.
    fn held(&self, i: usize, which: usize) -> SpriteId {
        self.first_held() + (HELD_IDS * i + which) as SpriteId
    }

    /// The sprite gun kind `kind` is drawn with while both hands are on
    /// it; `None` for anything else, or with no held picture.
    pub fn wielded_gear(&self, kind: u16) -> Option<SpriteId> {
        let i = self.defs.items.iter().position(|d| d.id == kind)?;
        let def = &self.defs.items[i];
        (def.gun.is_some() && !def.held_sprite.is_empty()).then(|| self.held(i, HELD_SUFFIX.len()))
    }

    /// The sprite item kind `kind` is drawn with in `slot` on a character:
    /// in a hand its held picture for that hand, elsewhere its worn one.
    /// `None` when the kind names no such picture (or is unknown). A short
    /// scan of the item table, with no allocation.
    pub fn gear(&self, kind: u16, slot: EquipSlot) -> Option<SpriteId> {
        let i = self.defs.items.iter().position(|d| d.id == kind)?;
        let def = &self.defs.items[i];
        match slot {
            EquipSlot::LeftHand | EquipSlot::RightHand => {
                let hand = if slot == EquipSlot::LeftHand {
                    Hand::Left
                } else {
                    Hand::Right
                };
                (!def.held_sprite.is_empty()).then(|| self.held(i, hand_index(hand)))
            }
            _ => (!def.worn_sprite.is_empty()).then(|| self.first_worn() + i as SpriteId),
        }
    }

    /// Push every item's worn and held entries, in id order (empty keys
    /// are dropped by the caller).
    pub(super) fn push_gear_entries(&self, out: &mut Vec<SpriteEntry<'a>>) {
        let defs = self.defs;
        let gear = |id, key, suffix| SpriteEntry {
            id,
            key,
            suffix,
            shape: SpriteShape::Character,
            heading: GEAR_HEADING,
            fallback: None,
            label: None,
            ghost: false,
        };
        for (i, d) in defs.items.iter().enumerate() {
            // A limb is drawn on the body, by its side ([`super::limbs`]).
            if d.organ.is_none() {
                out.push(gear(self.first_worn() + i as SpriteId, &d.worn_sprite, ""));
            }
        }
        for (i, d) in defs.items.iter().enumerate() {
            for (h, suffix) in HELD_SUFFIX.into_iter().enumerate() {
                out.push(gear(self.held(i, h), &d.held_sprite, suffix));
            }
            if d.gun.is_some() {
                let id = self.held(i, HELD_SUFFIX.len());
                out.push(gear(id, &d.held_sprite, WIELDED_SUFFIX));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::view::ThingKind;
    use crate::game::Defs;

    /// The built-in defs with a worn picture on just the hard hat (13) and
    /// a held one on just the wrench (1).
    fn defs() -> Defs {
        let mut defs = Defs::builtin().clone();
        for d in &mut defs.items {
            d.worn_sprite.clear();
            d.held_sprite.clear();
            match d.id {
                13 => d.worn_sprite = "entities/worn/hard_hat".into(),
                1 => d.held_sprite = "entities/held/wrench".into(),
                _ => {}
            }
        }
        defs
    }

    #[test]
    fn only_guns_have_a_wielded_picture() {
        let mut defs = defs();
        for d in &mut defs.items {
            d.held_sprite = format!("entities/held/{}", d.id);
        }
        let reg = SpriteRegistry::new(&defs);
        let entries = reg.entries();
        for d in &defs.items {
            let id = reg.wielded_gear(d.id);
            assert_eq!(id.is_some(), d.gun.is_some(), "{}", d.name);
            let Some(id) = id else { continue };
            let e = entries.iter().find(|e| e.id == id).expect("entry");
            assert_eq!((e.key, e.suffix), (d.held_sprite.as_str(), "_w"));
        }
    }

    #[test]
    fn worn_and_held_ids_match_their_entries() {
        let defs = defs();
        let reg = SpriteRegistry::new(&defs);
        let entries = reg.entries();
        let file = |id: Option<SpriteId>| {
            let e = entries.iter().find(|e| Some(e.id) == id).expect("entry");
            assert_eq!(e.shape, SpriteShape::Character);
            assert!(e.heading.sprite_per_heading && e.heading.mirror_west);
            format!("{}{}", e.key, e.suffix)
        };
        assert_eq!(
            file(reg.gear(13, EquipSlot::Head)),
            "entities/worn/hard_hat"
        );
        assert_eq!(
            file(reg.gear(1, EquipSlot::LeftHand)),
            "entities/held/wrench_l"
        );
        assert_eq!(
            file(reg.gear(1, EquipSlot::RightHand)),
            "entities/held/wrench_r"
        );
        // No worn picture for the wrench, no held one for the hat.
        assert_eq!(reg.gear(1, EquipSlot::Belt), None);
        assert_eq!(reg.gear(13, EquipSlot::LeftHand), None);
        assert_eq!(reg.gear(99, EquipSlot::Head), None);
    }

    #[test]
    fn gear_ids_come_after_every_other_sprite() {
        let defs = defs();
        let reg = SpriteRegistry::new(&defs);
        let last_decoration = defs
            .decorations
            .iter()
            .filter_map(|d| reg.id(ThingKind::Decoration(d.kind)))
            .max()
            .expect("a decoration with a picture");
        let hat = reg.gear(13, EquipSlot::Head).expect("worn");
        assert!(hat > last_decoration);
        let left = reg.gear(1, EquipSlot::LeftHand).expect("held");
        assert!(left > hat);
        assert_eq!(reg.gear(1, EquipSlot::RightHand), Some(left + 1));
    }
}
