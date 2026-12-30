//! Which sprite each kind of thing is drawn with, from the sprite keys in
//! [`Defs`] (`sprite: "entities/items/wrench"`, a path under
//! `assets/sprites/` without the extension).
//!
//! A [`SpriteId`] is a kind's place in the defs: [`GENERIC_ITEM`] first,
//! then the characters, the items and the decorations in file order, then
//! each item's worn and held pictures ([`gear`]), then each look of
//! what hangs on walls ([`fixtures`]), then the effects of shots ([`effects`]),
//! then the system map's icons ([`map_icons`]),
//! then what is laid over tiles ([`coats`]) and grows in trays ([`crops`]), then the blueprints'
//! ([`ghosts`]), then floor paint's and the pictures on screens ([`paint`]), the limbs' ([`limbs`]) and the shaped
//! tiles' ([`shaped`]).
//! The snapshot ([`SpriteRegistry::id`]) and the loader
//! ([`SpriteRegistry::entries`]) count the same way, so the same `Defs`
//! give the same ids on both sides with nothing stored between them.
//! Lookups are short scans of the def tables, with no allocation.

use crate::game::defs::{Defs, Who};
use crate::game::heading::HeadingDef;
use crate::game::view::ThingKind;
use crate::render::snapshot::SpriteId;

mod coats;
mod crops;
mod effects;
mod fixtures;
mod gear;
mod ghosts;
mod limbs;
mod map_icons;
mod paint;
mod shaped;
mod veins;
pub use effects::Effect;
pub use fixtures::{FixtureLook, DARK_SUFFIX};
pub use gear::{HELD_SUFFIX, WIELDED_SUFFIX};
pub use map_icons::MapIcon;
pub use shaped::{ShapedPart, ShapedPictures};

/// The sprite of an item whose def names none, or whose picture is
/// missing.
pub const GENERIC_ITEM: SpriteId = 0;

/// The picture of [`GENERIC_ITEM`].
pub const GENERIC_ITEM_KEY: &str = "entities/item";

/// How big a sprite is drawn, which the graphics renderer turns into a
/// size and anchor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpriteShape {
    /// A character: one tile wide, one and a half tall.
    Character,
    /// One tile.
    OneTile,
    /// A loose item: smaller than its tile, in the middle of it, so several
    /// lie side by side (`crate::game::spots`).
    Item,
    /// An object over its footprint `(w, h)`: `w` tiles right of its tile
    /// and `h` up.
    Footprint(u8, u8),
}

/// One sprite to load.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpriteEntry<'a> {
    /// Its id.
    pub id: SpriteId,
    /// Its picture under `assets/sprites/`, without the extension.
    pub key: &'a str,
    /// Added to `key` to name its file: `""` but for held pictures, one
    /// per hand ([`HELD_SUFFIX`]) and a gun's in both.
    pub suffix: &'static str,
    /// How big it is drawn.
    pub shape: SpriteShape,
    /// Whether it has images per heading.
    pub heading: HeadingDef,
    /// The sprite drawn instead when its picture is missing. It comes
    /// earlier in [`SpriteRegistry::entries`].
    pub fallback: Option<SpriteId>,
    /// For a medicine's picture: the colour its label (`<key>_label.png`
    /// beside it) is tinted, its main reagent's ([`label_tint`]).
    pub label: Option<(u8, u8, u8)>,
    /// Whether it is a blueprint's: its picture cut off its floor and
    /// tinted as it loads.
    pub ghost: bool,
}

/// The label colour of an item kind: that of the reagent it holds most
/// of, for medicine made up with contents (bottles, pills, medipens);
/// `None` for anything else.
pub fn label_tint(defs: &Defs, item: &crate::game::defs::ItemDef) -> Option<(u8, u8, u8)> {
    let medicine = item.medicine.as_ref()?;
    let (reagent, _) = medicine
        .contents
        .iter()
        .max_by_key(|&&(r, amount)| (amount, std::cmp::Reverse(r.index())))?;
    Some(defs.reagent(*reagent).color)
}

impl SpriteEntry<'_> {
    /// Its file under `assets/sprites/`: key, suffix and `.png` (per
    /// heading, `_s`, `_n` or `_e` goes before the `.png`).
    pub fn file(&self) -> String {
        format!("{}{}.png", self.key, self.suffix)
    }
}

/// The sprites of one set of [`Defs`].
#[derive(Debug, Clone, Copy)]
pub struct SpriteRegistry<'a> {
    defs: &'a Defs,
}

impl<'a> SpriteRegistry<'a> {
    /// The sprites `defs` name.
    pub fn new(defs: &'a Defs) -> Self {
        SpriteRegistry { defs }
    }

    fn first_item(&self) -> SpriteId {
        1 + self.defs.characters.len() as SpriteId
    }

    fn first_decoration(&self) -> SpriteId {
        self.first_item() + self.defs.items.len() as SpriteId
    }

    /// The sprite `kind` is drawn with, or `None` for a thing with no
    /// picture (a decoration whose def names none). An item with no
    /// picture of its own, or of an unknown type, is [`GENERIC_ITEM`].
    pub fn id(&self, kind: ThingKind) -> Option<SpriteId> {
        let defs = self.defs;
        let index = |n: usize| n as SpriteId;
        match kind {
            ThingKind::Player => self.character(Who::Player, None),
            ThingKind::Crew(role) => self.character(Who::Crew, role),
            ThingKind::Hostile => self.character(Who::Hostile, None),
            ThingKind::Item(id) => Some(
                defs.items
                    .iter()
                    .position(|d| d.id == id && !d.sprite.is_empty())
                    .map_or(GENERIC_ITEM, |i| self.first_item() + index(i)),
            ),
            ThingKind::Decoration(k) => defs
                .decorations
                .iter()
                .position(|d| d.kind == k && !d.sprite.is_empty())
                .map(|i| self.first_decoration() + index(i)),
        }
    }

    fn character(
        &self,
        who: Who,
        role: Option<crate::game::routine::CrewRole>,
    ) -> Option<SpriteId> {
        let def = self.defs.character(who, role)?;
        if def.sprite.is_empty() {
            return None;
        }
        let i = self
            .defs
            .characters
            .iter()
            .position(|d| std::ptr::eq(d, def))?;
        Some(1 + i as SpriteId)
    }

    /// Every sprite to load, in id order (a fallback before the sprites
    /// that use it). Kinds with no picture are left out.
    pub fn entries(&self) -> Vec<SpriteEntry<'a>> {
        let defs = self.defs;
        let mut out = vec![SpriteEntry {
            id: GENERIC_ITEM,
            key: GENERIC_ITEM_KEY,
            suffix: "",
            shape: SpriteShape::Item,
            heading: HeadingDef::default(),
            fallback: None,
            label: None,
            ghost: false,
        }];
        for (i, d) in defs.characters.iter().enumerate() {
            // A role's sprite falls back to the role-less one.
            let fallback = d
                .role
                .and_then(|_| self.character(d.who, None))
                .filter(|&id| id != 1 + i as SpriteId);
            out.push(SpriteEntry {
                id: 1 + i as SpriteId,
                key: &d.sprite,
                suffix: "",
                shape: SpriteShape::Character,
                heading: d.heading,
                fallback,
                label: None,
                ghost: false,
            });
        }
        for (i, d) in defs.items.iter().enumerate() {
            out.push(SpriteEntry {
                id: self.first_item() + i as SpriteId,
                key: &d.sprite,
                suffix: "",
                shape: SpriteShape::Item,
                heading: HeadingDef::default(),
                fallback: Some(GENERIC_ITEM),
                label: label_tint(defs, d),
                ghost: false,
            });
        }
        for (i, d) in defs.decorations.iter().enumerate() {
            out.push(SpriteEntry {
                id: self.first_decoration() + i as SpriteId,
                key: &d.sprite,
                suffix: "",
                shape: SpriteShape::Footprint(d.size.0, d.size.1),
                heading: d.heading,
                fallback: None,
                label: None,
                ghost: false,
            });
        }
        self.push_gear_entries(&mut out);
        self.push_fixture_entries(&mut out);
        self.push_effect_entries(&mut out);
        self.push_map_icon_entries(&mut out);
        self.push_coat_entries(&mut out);
        self.push_vein_entries(&mut out);
        self.push_crop_entries(&mut out);
        self.push_ghost_entries(&mut out);
        self.push_paint_entries(&mut out);
        self.push_limb_entries(&mut out);
        self.push_shaped_entries(&mut out);
        out.retain(|e| !e.key.is_empty());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::routine::CrewRole;

    #[test]
    fn medicine_labels_take_their_main_reagents_colour() {
        use crate::game::medical::Reagent;
        let defs = Defs::builtin();
        let item = |name: &str| defs.items.iter().find(|d| d.name == name).unwrap();
        let bicaridine = defs.reagent(Reagent::Bicaridine).color;
        assert_eq!(
            label_tint(defs, item("Bicaridine Bottle")),
            Some(bicaridine)
        );
        assert_eq!(label_tint(defs, item("Bicaridine Pill")), Some(bicaridine));
        let epinephrine = defs.reagent(Reagent::Epinephrine).color;
        assert_eq!(
            label_tint(defs, item("Epinephrine Medipen")),
            Some(epinephrine)
        );
        // An empty syringe and a wrench have no label.
        assert_eq!(label_tint(defs, item("Syringe")), None);
        assert_eq!(label_tint(defs, item("Wrench")), None);
        // Each bottle's entry carries its tint to the loader.
        let reg = reg();
        let entries = reg.entries();
        let bottle = entries
            .iter()
            .find(|e| e.key == "entities/items/bottle" && e.label == Some(bicaridine));
        assert!(bottle.is_some());
    }

    fn reg() -> SpriteRegistry<'static> {
        SpriteRegistry::new(Defs::builtin())
    }

    #[test]
    fn ids_follow_the_defs_and_match_the_entries() {
        let entries = reg().entries();
        let key = |kind| {
            let id = reg().id(kind).expect("has a sprite");
            entries.iter().find(|e| e.id == id).expect("entry").key
        };
        assert_eq!(key(ThingKind::Player), "entities/player");
        assert_eq!(key(ThingKind::Crew(None)), "entities/crew");
        assert_eq!(
            key(ThingKind::Crew(Some(CrewRole::Engineer))),
            "entities/crew_engineer"
        );
        assert_eq!(key(ThingKind::Item(3)), "entities/items/battery");
        assert_eq!(key(ThingKind::Decoration(1)), "entities/reactor");
    }

    #[test]
    fn unknown_items_are_generic_and_unknown_decorations_undrawn() {
        assert_eq!(reg().id(ThingKind::Item(9999)), Some(GENERIC_ITEM));
        assert_eq!(reg().id(ThingKind::Decoration(99)), None);
    }

    #[test]
    fn ids_are_unique_and_fallbacks_come_first() {
        let entries = reg().entries();
        for (i, e) in entries.iter().enumerate() {
            assert!(entries[..i].iter().all(|o| o.id != e.id), "{e:?}");
            if let Some(f) = e.fallback {
                assert!(entries[..i].iter().any(|o| o.id == f), "{e:?}");
            }
        }
        let engineer = reg().id(ThingKind::Crew(Some(CrewRole::Engineer)));
        let e = entries.iter().find(|e| Some(e.id) == engineer).unwrap();
        assert_eq!(e.fallback, reg().id(ThingKind::Crew(None)));
    }
}
