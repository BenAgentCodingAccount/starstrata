//! Heat made and lost outside the pressure step: fires and blasts warm a
//! tile ([`Atmosphere::add_heat`]), and the hull soaks heat up and gives
//! it back, pulling every tile slowly toward room temperature
//! ([`Atmosphere::cool`]). The step itself only moves heat
//! (`step.rs`, rule 7).

use super::{Atmosphere, ROOM_TEMPERATURE, STANDARD_AMOUNT};

/// Ticks between two coolings ([`Atmosphere::cool`]).
pub const COOL_EVERY: u64 = 10;

/// The share of its distance from room temperature a tile loses each
/// cooling: 1 in this. At 10 ticks a second, cooling every
/// [`COOL_EVERY`] ticks, a hot room loses most of its heat in about a
/// minute.
pub const COOL_SHARE: i64 = 60;

/// After air or heat crossed between `a` and `b` (levels, docks): if
/// either may hold a tile away from room temperature, so may both, since
/// what crossed can be no farther from it than what it came from.
pub(super) fn share_unsettled(a: &mut Atmosphere, b: &mut Atmosphere) {
    let unsettled = a.heat_unsettled || b.heat_unsettled;
    a.heat_unsettled = unsettled;
    b.heat_unsettled = unsettled;
}

impl Atmosphere {
    /// Warm tile (x, y) by `heat`: the energy that would warm a tile of
    /// standard air by `heat` hundredths of a kelvin, so a tile of thin
    /// air warms more. Wakes the pressure step, since hot air pushes out.
    /// Returns whether there was air there to warm.
    pub fn add_heat(&mut self, x: u16, y: u16, heat: u32) -> bool {
        let Some(idx) = self.idx(x, y) else {
            return false;
        };
        let total = self.mix(x, y).total();
        if total == 0 || heat == 0 {
            return false;
        }
        let energy = u64::from(heat) * u64::from(STANDARD_AMOUNT);
        self.back_energy[idx] = self.back_energy[idx].saturating_add(energy);
        self.temperatures[idx] = u32::try_from(self.back_energy[idx] / total).unwrap_or(u32::MAX);
        self.dirty = true;
        self.heat_unsettled = true;
        true
    }

    /// Whether some tile may be away from room temperature, hot or cold
    /// (see `cool`): while not, nothing on the level is hot enough to
    /// catch fire.
    pub fn heat_unsettled(&self) -> bool {
        self.heat_unsettled
    }

    /// Bring the air on tile (x, y) `pct` percent of the way down to room
    /// temperature, if it is hotter.
    pub fn chill(&mut self, x: u16, y: u16, pct: u32) {
        let Some(idx) = self.idx(x, y) else {
            return;
        };
        let total = self.mix(x, y).total();
        let over = self.temperatures[idx].saturating_sub(ROOM_TEMPERATURE);
        if total == 0 || over == 0 {
            return;
        }
        let t = self.temperatures[idx] - (u64::from(over) * u64::from(pct.min(100)) / 100) as u32;
        self.temperatures[idx] = t;
        self.back_energy[idx] = total * u64::from(t);
        self.dirty = true;
    }

    /// The hull's pull: each tile with air loses one [`COOL_SHARE`]th of
    /// its distance from room temperature (rounded toward it, so a tile
    /// within `COOL_SHARE` hundredths of a kelvin stays). Wakes the
    /// pressure step if any tile changed. Returns whether any did.
    ///
    /// Skips the level while its heat is settled (`heat_unsettled`):
    /// every tile within `COOL_SHARE` of room temperature, which nothing
    /// but heat made or crossing in changes (moving air and heat about
    /// only averages temperatures), so the skip changes nothing.
    pub fn cool(&mut self) -> bool {
        if !self.heat_unsettled {
            return false;
        }
        let mut changed = false;
        for idx in 0..self.temperatures.len() {
            let t = i64::from(self.temperatures[idx]);
            let step = (t - i64::from(ROOM_TEMPERATURE)) / COOL_SHARE;
            if step == 0 {
                continue;
            }
            let total: u64 = self.amounts.iter().map(|row| u64::from(row[idx])).sum();
            if total == 0 {
                continue;
            }
            let t = (t - step) as u32;
            self.temperatures[idx] = t;
            self.back_energy[idx] = total * u64::from(t);
            changed = true;
        }
        self.dirty |= changed;
        // Still unsettled while any tile is far enough off to cool again.
        self.heat_unsettled = changed
            && self.temperatures.iter().any(|&t| {
                t != 0 && (i64::from(t) - i64::from(ROOM_TEMPERATURE)).abs() >= COOL_SHARE
            });
        changed
    }
}
