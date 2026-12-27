//! Crafting: things that come out as good as what they are made of and who
//! made them (`crafting.ron`).
//!
//! [`make`] works out the stats of what is made, once, from what each
//! material is like and its grade ([`grade`]) by weighted formulas ([`formula`]), and
//! has them kept as a variant ([`variants`]). An item then carries only its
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

use crate::game::defs::{main_input, Defs, MaterialProps};
use crate::game::world::Item;

/// Some of one thing that goes into what is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Feedstock {
    /// The item kind.
    pub item: u16,
    pub variant: Option<VariantId>,
    pub count: u16,
}

/// Some of a material, as a formula takes it: what it is like, its grade and
/// how much.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Portion {
    pub props: MaterialProps,
    pub grade: u8,
    pub count: u16,
}

/// `from` as a material; `None` for what is none.
fn portion(defs: &Defs, variants: &ItemVariants, from: &Feedstock) -> Option<Portion> {
    Some(Portion {
        props: defs.crafting.material(from.item)?.props,
        grade: grade::grade_of(variants, from.variant),
        count: from.count,
    })
}

/// What item kind `item` is, made `from` that by someone at `level`; `None`
/// for one that is like any of its kind.
pub fn derive(
    defs: &Defs,
    variants: &ItemVariants,
    item: u16,
    from: &[Feedstock],
    level: u8,
) -> Option<VariantRecord> {
    if let Some(def) = defs.crafting.gear(item) {
        return gear::derive(defs, variants, def, from, level);
    }
    let product = defs.crafting.product(item)?;
    let materials: Vec<_> = (from.iter())
        .filter_map(|f| portion(defs, variants, f))
        .collect();
    let inputs = formula::Inputs::new(&defs.crafting, &materials, level);
    let stats = product.stats.iter().map(|s| (s.stat, inputs.stat(s)));
    let main = main_input(formula::by_kind(from));
    Some(VariantRecord::made(item, main, stats.collect()))
}

/// The variant item kind `item` is when made `from` that by someone at
/// `level`.
pub fn make(world: &mut World, item: u16, from: &[Feedstock], level: u8) -> Option<VariantId> {
    let variants = world.resource::<ItemVariants>();
    let record = derive(world.resource::<Defs>(), variants, item, from, level)?;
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
