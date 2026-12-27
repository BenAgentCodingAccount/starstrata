//! Battery banks: tiles that store a network's spare power and give it
//! back when its producers fall short, so machines, lights and life support
//! ride out a reactor's refuelling. How much one holds and how fast it
//! fills and empties is its tile's `battery` in `tiles.ron`
//! ([`BatteryDef`]); what each holds now is kept on its level
//! ([`crate::game::level::Level::batteries`], saved).
//!
//! A bank draws nothing itself. It joins the networks of the cables beside
//! it, as a machine does, and shares its power across docks and risers.

use std::collections::BTreeMap;

use crate::game::defs::{BatteryDef, Stat, StatOverrides};
use crate::game::level::Level;
use crate::game::world::TileKind;

/// The charge of each battery tile that has any, by `(x, y)`.
pub type Charges = BTreeMap<(u16, u16), u32>;

/// Every level's batteries, for [`super::share_across`].
pub struct Banks<'a> {
    /// What a plain bank can hold and pass.
    pub def: BatteryDef,
    /// What those that differ can, by level, in the order of `charges`.
    pub own: &'a [BTreeMap<(u16, u16), BatteryDef>],
    /// Each level's charges, in the order of the networks shared over.
    pub charges: &'a [Charges],
}

impl Banks<'_> {
    /// What the bank at `at` of the level numbered `level` can hold and pass.
    pub fn def_of(&self, level: usize, at: (u16, u16)) -> BatteryDef {
        let own = self.own.get(level).and_then(|l| l.get(&at));
        own.copied().unwrap_or(self.def)
    }
}

/// What the bank at `(x, y)` of `level` can hold and pass, a plain one being
/// `def`: more with a good part in it ([`crate::game::crafting::parts`]).
pub fn of_tile(level: &Level, def: BatteryDef, (x, y): (u16, u16)) -> BatteryDef {
    let its = level.tile_override(x, y);
    BatteryDef {
        capacity: StatOverrides::scaled(its, Stat::BatteryCapacity, def.capacity),
        max_charge_rate: StatOverrides::scaled(its, Stat::BatteryChargeRate, def.max_charge_rate),
        max_discharge_rate: StatOverrides::scaled(
            its,
            Stat::BatteryDischargeRate,
            def.max_discharge_rate,
        ),
    }
}

/// The banks of `level` that are not plain, with [`of_tile`].
pub fn own_of(level: &Level, def: BatteryDef) -> BTreeMap<(u16, u16), BatteryDef> {
    let changed = level.tile_overrides().keys().copied();
    changed
        .filter(|&(x, y)| level.tile_map.tile(x, y) == Some(TileKind::Battery))
        .map(|at| (at, of_tile(level, def, at)))
        .collect()
}

/// What a bank holding `charge` can give this tick.
pub fn can_give(def: BatteryDef, charge: u32) -> u32 {
    charge.min(def.max_discharge_rate)
}

/// What a bank holding `charge` can take this tick.
fn can_take(def: BatteryDef, charge: u32) -> u32 {
    def.capacity.saturating_sub(charge).min(def.max_charge_rate)
}

/// The charge of each of a network's `banks`, `(what it can do, charge)`,
/// after a tick in which `used`
/// power went to consumers that ask for `demand`, out of a `supply` from
/// producers: they fill from what is over once everything asked for is
/// met, or give what the producers fell short by, the first bank first.
///
/// Power left over because the next consumer in line needs more than there
/// is does not charge them: that would light it one tick and drop it the
/// next.
pub fn settle(banks: &[(BatteryDef, u32)], supply: u32, demand: u32, used: u32) -> Vec<u32> {
    let mut short = used.saturating_sub(supply);
    let mut spare = supply.saturating_sub(demand);
    banks
        .iter()
        .map(|&(def, charge)| {
            let gives = can_give(def, charge).min(short);
            let takes = can_take(def, charge).min(spare);
            short -= gives;
            spare -= takes;
            charge - gives + takes
        })
        .collect()
}

#[cfg(test)]
mod tests;
