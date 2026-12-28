//! Guns and gear that come out as good as their parts and their maker
//! (`gear` in `crafting.ron`).
//!
//! What a gun's chassis or a vest's plates do for it is worked out **once**,
//! as it is made, and kept in its variant
//! ([`VariantRecord::sets`]) as multipliers. Shooting, being hit and
//! carrying then look one number up ([`mult`]); one that is not made here (a
//! raider's, a trader's) has no variant and is just what `items.ron` says.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::{ItemVariants, VariantId, Ware};
use crate::game::defs::{
    combined, scaled, ArmorRating, CraftStat, EffectDef, GearDef, GunFeed, HandlingDef, ItemDef,
    Stat, StatOverrides, PLAIN,
};
use crate::game::world::Item;

/// The most armour ever takes off a hit past its threshold, in percent.
const MOST_PCT: u32 = 90;

/// What `gear` with `fill` in it, itself as good as `stats` say, multiplies
/// its numbers by. A part nobody can say anything of changes nothing.
pub(super) fn effects(
    variants: &ItemVariants,
    gear: &GearDef,
    fill: &[Ware],
    stats: &[(CraftStat, u16)],
) -> StatOverrides {
    let good = |effect: &EffectDef| {
        if effect.part == gear.item {
            let own = stats.iter().find(|(stat, _)| *stat == effect.from);
            return own.map(|&(_, good)| good);
        }
        let part = fill.iter().find(|f| f.item == effect.part)?;
        variants.get(part.variant?)?.stat(effect.from)
    };
    StatOverrides(combined(&gear.effects, good))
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
    if let Some(organ) = &mut def.organ {
        let by = |n: u16, stat| u16::try_from(scaled(n.into(), of(stat))).unwrap_or(u16::MAX);
        organ.stats.works = by(organ.stats.works, Stat::Function);
        organ.stats.night = by(organ.stats.night, Stat::NightSight);
    }
    if let Some(clip) = &mut def.clip {
        clip.holds = scaled(clip.holds, of(Stat::AmmoCap));
    }
    def
}

#[cfg(test)]
mod tests;
