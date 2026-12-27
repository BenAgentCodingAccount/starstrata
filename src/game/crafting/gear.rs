//! Guns and gear that come out as good as their parts and their maker
//! (`gear` in `crafting.ron`).
//!
//! What a gun's chassis or a vest's plates do for it is worked out **once**,
//! by [`derive`] as it is made, and kept in its variant
//! ([`VariantRecord::sets`]) as multipliers. Shooting, being hit and
//! carrying then look one number up ([`mult`]); one that is not made here (a
//! raider's, a trader's) has no variant and is just what `items.ron` says.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::{formula, portion, Feedstock, ItemVariants, VariantId, VariantRecord};
use crate::game::defs::{
    combined, main_input, scaled, ArmorRating, Defs, EffectDef, GearDef, GunFeed, HandlingDef,
    ItemDef, Stat, StatOverrides, PLAIN,
};
use crate::game::world::Item;

/// The most armour ever takes off a hit past its threshold, in percent.
const MOST_PCT: u32 = 90;

/// `gear`, made `from` that by someone at `level`; `None` when nothing in it
/// says how good it is, so that it is like any other.
pub(super) fn derive(
    defs: &Defs,
    variants: &ItemVariants,
    gear: &GearDef,
    from: &[Feedstock],
    level: u8,
) -> Option<VariantRecord> {
    let record = |f: &Feedstock| f.variant.and_then(|id| variants.get(id));
    // A component counts as what it is mostly made of.
    let material = |f: &Feedstock| record(f).and_then(|r| r.material);
    let as_material = |f: &Feedstock| {
        let own = portion(defs, variants, f);
        own.or_else(|| {
            let (item, variant) = (material(f)?, None);
            portion(
                defs,
                variants,
                &Feedstock {
                    item,
                    variant,
                    ..*f
                },
            )
        })
    };
    let materials: Vec<_> = from.iter().filter_map(as_material).collect();
    let mut stats = Vec::new();
    if !materials.is_empty() {
        let inputs = formula::Inputs::new(&defs.crafting, &materials, level);
        stats.extend(gear.stats.iter().map(|s| (s.stat, inputs.stat(s))));
    }
    let good = |effect: &EffectDef| {
        if effect.part == gear.item {
            let own = stats.iter().find(|(stat, _)| *stat == effect.from);
            return own.map(|&(_, good)| good);
        }
        let parts = from.iter().filter(|f| f.item == effect.part);
        parts.filter_map(|f| record(f)?.stat(effect.from)).min()
    };
    let sets = StatOverrides(combined(&gear.effects, good));
    if stats.is_empty() && sets.is_empty() {
        return None;
    }
    let named_for = match gear.body {
        Some(body) => from.iter().find(|f| f.item == body).and_then(material),
        None => main_input(formula::by_kind(from)),
    };
    Some(VariantRecord {
        sets,
        ..VariantRecord::made(gear.item, named_for, stats)
    })
}

/// What `variant` multiplies `stat` by, in 1/1000.
pub fn variant_mult(world: &World, variant: Option<VariantId>, stat: Stat) -> u32 {
    let Some(id) = variant else {
        return PLAIN;
    };
    let all = world.get_resource::<ItemVariants>();
    let sets = all.and_then(|v| v.get(id)).map(|r| &r.sets);
    StatOverrides::mult(sets, stat)
}

/// What the item `item` multiplies `stat` by, in 1/1000.
pub fn mult(world: &World, item: Entity, stat: Stat) -> u32 {
    let variant = world.get::<Item>(item).and_then(|i| i.variant);
    variant_mult(world, variant, stat)
}

/// `rating` of armour `integrity` thousandths as good.
pub fn armour(rating: ArmorRating, integrity: u32) -> ArmorRating {
    if integrity == PLAIN {
        return rating;
    }
    ArmorRating {
        threshold: scaled(rating.threshold, integrity),
        pct: scaled(rating.pct, integrity).min(MOST_PCT.max(rating.pct)),
        ..rating
    }
}

/// `handling` of a gun that spreads its shots by `spread` thousandths.
pub fn handled(mut handling: HandlingDef, spread: u32) -> HandlingDef {
    for hold in [&mut handling.one, &mut handling.two] {
        hold.spread = scaled(hold.spread, spread);
    }
    handling
}

/// `def` with the numbers one with `sets` goes by, for showing them.
pub fn as_made(def: &ItemDef, sets: &StatOverrides) -> ItemDef {
    let of = |stat| StatOverrides::mult(Some(sets), stat);
    let mut def = def.clone();
    def.mass_g = scaled(def.mass_g, of(Stat::Mass));
    if let Some(armor) = &mut def.armor {
        for rating in &mut armor.against {
            *rating = armour(*rating, of(Stat::Integrity));
        }
    }
    if let Some(gun) = &mut def.gun {
        gun.shot.damage = scaled(gun.shot.damage, of(Stat::Damage));
        let range = scaled(gun.shot.range.into(), of(Stat::Range));
        gun.shot.range = u16::try_from(range).unwrap_or(u16::MAX);
        if let GunFeed::Loose { holds, .. } | GunFeed::Own { holds, .. } = &mut gun.feed {
            *holds = scaled(*holds, of(Stat::AmmoCap));
        }
    }
    if let Some(clip) = &mut def.clip {
        clip.holds = scaled(clip.holds, of(Stat::AmmoCap));
    }
    def
}

#[cfg(test)]
mod tests;
