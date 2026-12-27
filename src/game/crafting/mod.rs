//! Crafting: things that come out as good as what they are made of and who
//! made them (`crafting.ron`).
//!
//! [`make`] works out the stats of what is made, once, from what each
//! material is like ([`props_of`]) by weighted formulas ([`formula`]), and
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
pub mod parts;
pub mod variants;

pub use formula::describe_formula;
pub use parts::{InstalledPart, InstalledParts};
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

/// What `item` of `variant` is like as a material: its own numbers, or its
/// kind's. `None` for what is no material.
pub fn props_of(
    defs: &Defs,
    variants: &ItemVariants,
    item: u16,
    variant: Option<VariantId>,
) -> Option<MaterialProps> {
    let own = variant
        .and_then(|id| variants.get(id))
        .and_then(|r| r.props);
    own.or_else(|| Some(defs.crafting.material(item)?.props))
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
        .filter_map(|f| Some((props_of(defs, variants, f.item, f.variant)?, f.count)))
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

/// What `item` is called: "Steel Chassis".
pub fn name_of(world: &World, item: Item) -> String {
    let material = variant_of(world, item).and_then(|r| r.material);
    let defs = world.resource::<Defs>();
    defs.made_name(item.item_type_id, material)
}

#[cfg(test)]
mod tests;
