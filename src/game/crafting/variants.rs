//! What items of one kind can differ in, each way of being kept once and
//! called by its number: thousands of the same chassis share one record, and
//! two stacks are the same thing exactly when kind and number are.

use std::collections::BTreeMap;

use bevy_ecs::system::Resource;
use serde::{Deserialize, Serialize};

use super::formula::FULL;
use super::grade;
use crate::game::defs::{CraftStat, Defs, Stat, StatOverrides};

/// The number of a [`VariantRecord`]: its place in [`ItemVariants`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct VariantId(pub u32);

/// One way an item of a kind can be.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct VariantRecord {
    /// The item kind.
    pub base_item: u16,
    /// The item kind it is mostly made of.
    pub material: Option<u16>,
    /// How good it is at what, each out of 1000, in the stats' order.
    pub stats: Vec<(CraftStat, u16)>,
    /// For a gun or gear: what that and its parts come to, as multipliers of
    /// what its kind does ([`super::gear`]).
    pub sets: StatOverrides,
    /// For a material: how good it is, if not normal ([`grade`]).
    pub grade: Option<u8>,
}

impl VariantRecord {
    /// Item kind `base_item` made mostly of `material`, with `stats` in any
    /// order.
    pub fn made(base_item: u16, material: Option<u16>, stats: Vec<(CraftStat, u16)>) -> Self {
        Self {
            base_item,
            material,
            stats,
            sets: StatOverrides::default(),
            grade: None,
        }
    }

    /// Material `base_item` of `grade`.
    pub fn of_grade(base_item: u16, grade: u8) -> Self {
        Self {
            grade: Some(grade),
            ..Self::made(base_item, None, Vec::new())
        }
    }

    /// Its `stat`, if it has one.
    pub fn stat(&self, stat: CraftStat) -> Option<u16> {
        let found = self.stats.iter().find(|(s, _)| *s == stat);
        found.map(|&(_, n)| n)
    }

    /// Whether there can be such a thing, for loading a save.
    fn is_valid(&self, defs: &Defs) -> bool {
        let known = |item: u16| defs.item(item).is_some();
        let in_order = self.stats.windows(2).all(|s| s[0].0 < s[1].0);
        let full = |&(_, n): &(CraftStat, u16)| u32::from(n) <= FULL;
        let mut sets = self.sets.0.iter();
        let sane = |(stat, by): (&Stat, &i64)| stat.is_multiplier() && (1..=1_000_000).contains(by);
        sets.all(sane)
            && known(self.base_item)
            && self.material.is_none_or(known)
            && in_order
            && self.stats.iter().all(full)
            && self.grade.is_none_or(|g| {
                let graded = defs.crafting.material(self.base_item);
                graded.is_some_and(|m| m.graded)
                    && (1..=grade::FINEST).contains(&g)
                    && g != grade::NORMAL
            })
    }
}

/// Every variant there has been in this game. None is ever taken out, so a
/// number always means the same; there are at most as many as recipes times
/// levels of skill, for each material, and for a gun each mix of parts it was
/// ever made of.
#[derive(Debug, Clone, PartialEq, Eq, Default, Resource, Serialize, Deserialize)]
#[serde(from = "Vec<VariantRecord>", into = "Vec<VariantRecord>")]
pub struct ItemVariants {
    records: Vec<VariantRecord>,
    /// The number of each. By the whole record: no two can be mixed up.
    ids: BTreeMap<VariantRecord, VariantId>,
}

impl From<Vec<VariantRecord>> for ItemVariants {
    fn from(records: Vec<VariantRecord>) -> Self {
        let numbered = (0..).map(VariantId);
        Self {
            ids: records.iter().cloned().zip(numbered).collect(),
            records,
        }
    }
}

impl From<ItemVariants> for Vec<VariantRecord> {
    fn from(variants: ItemVariants) -> Self {
        variants.records
    }
}

impl ItemVariants {
    /// The number of `record`, the one it has if there has been one like it.
    pub fn intern(&mut self, mut record: VariantRecord) -> VariantId {
        record.stats.sort_unstable();
        if let Some(&id) = self.ids.get(&record) {
            return id;
        }
        let id = VariantId(u32::try_from(self.records.len()).expect("fewer than 4 billion"));
        self.records.push(record.clone());
        self.ids.insert(record, id);
        id
    }

    /// The record numbered `id`.
    pub fn get(&self, id: VariantId) -> Option<&VariantRecord> {
        self.records.get(id.0 as usize)
    }

    /// Whether an item of kind `item` can be variant `id`.
    pub fn fits(&self, item: u16, id: Option<VariantId>) -> bool {
        id.is_none_or(|id| self.get(id).is_some_and(|r| r.base_item == item))
    }

    /// Whether these can be a game's, for loading a save: each a thing there
    /// can be, and there once.
    pub(crate) fn is_valid(&self, defs: &Defs) -> bool {
        self.ids.len() == self.records.len() && self.records.iter().all(|r| r.is_valid(defs))
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHASSIS: u16 = 146;
    const STEEL: u16 = 4;

    fn chassis(integrity: u16) -> VariantRecord {
        let stats = vec![
            (CraftStat::Lightness, 300),
            (CraftStat::Integrity, integrity),
        ];
        VariantRecord::made(CHASSIS, Some(STEEL), stats)
    }

    #[test]
    fn the_same_thing_has_one_number_and_any_difference_another() {
        let mut all = ItemVariants::default();
        let id = all.intern(chassis(500));
        let mut turned = chassis(500);
        turned.stats.reverse();
        assert_eq!(all.intern(turned), id, "in whatever order");
        assert_eq!(all.len(), 1);
        let kind = VariantRecord {
            base_item: 145,
            ..chassis(500)
        };
        let of_titanium = VariantRecord {
            material: Some(99),
            ..chassis(500)
        };
        for other in [chassis(501), kind, of_titanium] {
            assert_ne!(all.intern(other), id);
        }
        assert_eq!(all.len(), 4);
        assert_eq!(all.get(id).unwrap().stat(CraftStat::Integrity), Some(500));
        assert_eq!(all.get(id).unwrap().stat(CraftStat::Focus), None);
        assert!(all.fits(CHASSIS, Some(id)) && all.fits(STEEL, None));
        assert!(!all.fits(STEEL, Some(id)) && !all.fits(CHASSIS, Some(VariantId(99))));
    }

    #[test]
    fn a_save_gives_back_the_same_numbers() {
        let mut all = ItemVariants::default();
        let ids = [chassis(1), chassis(3), chassis(2)].map(|r| all.intern(r));
        let text = ron::to_string(&all).unwrap();
        let mut loaded: ItemVariants = ron::from_str(&text).unwrap();
        assert_eq!(loaded, all);
        assert_eq!(loaded.intern(chassis(3)), ids[1]);
        let defs = Defs::builtin();
        assert!(loaded.is_valid(defs));
        let bad = |records: Vec<VariantRecord>| !ItemVariants::from(records).is_valid(defs);
        assert!(bad(vec![chassis(1)]), "out of order");
        let sorted = all.get(ids[0]).unwrap().clone();
        assert!(bad(vec![sorted.clone(), sorted.clone()]), "twice");
        let mut over = sorted.clone();
        over.stats[0].1 = 1001;
        assert!(bad(vec![over]));
        assert!(bad(vec![VariantRecord {
            base_item: 9999,
            ..sorted
        }]));
    }
}
