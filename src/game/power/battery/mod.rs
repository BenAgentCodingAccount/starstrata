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

use crate::game::defs::BatteryDef;

/// The charge of each battery tile that has any, by `(x, y)`.
pub type Charges = BTreeMap<(u16, u16), u32>;

/// Every level's batteries, for [`super::share_across`].
pub struct Banks<'a> {
    /// What every bank can hold and pass.
    pub def: BatteryDef,
    /// Each level's charges, in the order of the networks shared over.
    pub charges: &'a [Charges],
}

/// What a bank holding `charge` can give this tick.
pub fn can_give(def: BatteryDef, charge: u32) -> u32 {
    charge.min(def.max_discharge_rate)
}

/// What a bank holding `charge` can take this tick.
fn can_take(def: BatteryDef, charge: u32) -> u32 {
    def.capacity.saturating_sub(charge).min(def.max_charge_rate)
}

/// The charge of each of a network's banks after a tick in which `used`
/// power went to consumers that ask for `demand`, out of a `supply` from
/// producers: they fill from what is over once everything asked for is
/// met, or give what the producers fell short by, the first bank first.
///
/// Power left over because the next consumer in line needs more than there
/// is does not charge them: that would light it one tick and drop it the
/// next.
pub fn settle(def: BatteryDef, charges: &[u32], supply: u32, demand: u32, used: u32) -> Vec<u32> {
    let mut short = used.saturating_sub(supply);
    let mut spare = supply.saturating_sub(demand);
    charges
        .iter()
        .map(|&charge| {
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
