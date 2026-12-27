//! Crafting: things that come out as good as what they are made of and who
//! made them (`crafting.ron`).
//!
//! [`make`] works out the stats of what is made, once, from what is in each
//! slot of its recipe, how good that is ([`grade`]) and the maker's skill, by
//! weighted formulas ([`formula`]), and has them kept as a variant ([`variants`]). An item then carries only its
//! variant's number ([`Item::variant`]): reading a stat is a lookup, and
//! nothing is worked out again as the game runs. See
//! `docs/design/crafting.md`.
//!
//! [`Item::variant`]: crate::game::world::Item::variant

use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

pub mod formula;
pub mod gear;
pub mod grade;
pub mod parts;
pub mod variants;

pub use parts::{InstalledPart, InstalledParts, PartWish};
pub use variants::{ItemVariants, VariantId, VariantRecord};

use crate::game::defs::Defs;
use crate::game::world::Item;

/// Things that are all the same: a kind of item and which of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Ware {
    pub item: u16,
    pub variant: Option<VariantId>,
}

impl Ware {
    /// What `item` is one of.
    pub fn of(item: &Item) -> Self {
        Self {
            item: item.item_type_id,
            variant: item.variant,
        }
    }

    /// The item kind it is made of as far as its name goes: a material is
    /// made of itself, a component of what it is named for.
    pub fn material(self, defs: &Defs, variants: &ItemVariants) -> Option<u16> {
        match defs.crafting.material(self.item) {
            Some(_) => Some(self.item),
            None => variants.get(self.variant?)?.material,
        }
    }

    /// What it is called.
    pub fn name(self, world: &World) -> String {
        let one = world.resource::<Defs>().new_item(self.item, 1);
        let variant = self.variant;
        name_of(world, Item { variant, ..one })
    }
}

/// What is just any of its kind.
impl From<u16> for Ware {
    fn from(item: u16) -> Self {
        let variant = None;
        Self { item, variant }
    }
}

/// What item kind `item` is with the slots of its recipe filled with `fill`,
/// in their order, by someone at `level`; `None` for one that is like any of
/// its kind.
pub fn derive(
    defs: &Defs,
    variants: &ItemVariants,
    item: u16,
    fill: &[Ware],
    level: u8,
) -> Option<VariantRecord> {
    let formulas = defs.crafting.stats_of(item);
    let slots = &defs.fabricator.makes(item)?.slots[..];
    let outcomes = formula::outcomes(defs, variants, formulas, (slots, fill), level);
    let stats: Vec<_> = outcomes.iter().map(|o| (o.stat, o.reached)).collect();
    let named_for = fill.first().and_then(|f| f.material(defs, variants));
    let sets = match defs.crafting.gear(item) {
        Some(gear) => gear::effects(variants, gear, fill, &stats),
        None => Default::default(),
    };
    let plain = stats.is_empty() && sets.is_empty();
    (!plain).then(|| VariantRecord {
        sets,
        ..VariantRecord::made(item, named_for, stats)
    })
}

/// The variant item kind `item` is when made so ([`derive`]).
pub fn make(world: &mut World, item: u16, fill: &[Ware], level: u8) -> Option<VariantId> {
    let variants = world.resource::<ItemVariants>();
    let record = derive(world.resource::<Defs>(), variants, item, fill, level)?;
    Some(world.resource_mut::<ItemVariants>().intern(record))
}

/// What `item` is, if it is not just any of its kind.
pub fn variant_of(world: &World, item: Item) -> Option<&VariantRecord> {
    world.get_resource::<ItemVariants>()?.get(item.variant?)
}

/// What `item` is called: "Steel Chassis", "Copper Ore 7" for one of a grade
/// other than normal.
pub fn name_of(world: &World, item: Item) -> String {
    let record = variant_of(world, item);
    let defs = world.resource::<Defs>();
    let name = defs.made_name(item.item_type_id, record.and_then(|r| r.material));
    match record.and_then(|r| r.grade) {
        Some(grade) => format!("{name} {grade}"),
        None => name,
    }
}

#[cfg(test)]
mod tests;
