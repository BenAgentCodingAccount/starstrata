//! An amount of gas on the move or in a pipe: how much of each kind, and
//! its heat. Nothing here is ever made or lost: what is taken out is
//! exactly what is put in elsewhere.

use serde::{Deserialize, Serialize};

use crate::game::atmosphere::{Gas, GAS_COUNT, ROOM_TEMPERATURE, STANDARD_AMOUNT, STANDARD_O2};

/// Gas, wherever it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Gases {
    /// How much of each gas, in the order of `GAS_ALL`.
    pub amounts: [u64; GAS_COUNT],
    /// Amount times hundredths of a kelvin.
    pub heat: u64,
}

/// `part` of `whole` of `n`.
fn share(n: u64, part: u64, whole: u64) -> u64 {
    (u128::from(n) * u128::from(part) / u128::from(whole.max(1))) as u64
}

/// Pascals of a tile of [`STANDARD_AMOUNT`] at [`ROOM_TEMPERATURE`].
const STANDARD_PA: u128 = 101_325;

impl Gases {
    /// All of it.
    pub fn total(&self) -> u64 {
        self.amounts.iter().sum()
    }

    /// Hundredths of a kelvin; room temperature with nothing there.
    pub fn temperature(&self) -> u64 {
        self.heat
            .checked_div(self.total())
            .unwrap_or(u64::from(ROOM_TEMPERATURE))
    }

    /// Its pressure in `volume` thousandths of a tile.
    pub fn pressure_pa(&self, volume: u64) -> u64 {
        let whole = u128::from(STANDARD_AMOUNT) * u128::from(ROOM_TEMPERATURE);
        // Heat is amount times temperature, which is all pressure needs.
        let pa = u128::from(self.heat) * STANDARD_PA * 1000;
        (pa / (whole * u128::from(volume.max(1)))) as u64
    }

    /// The least gas at `temperature` that makes `pa` in `volume`.
    pub fn amount_for(pa: u64, volume: u64, temperature: u64) -> u64 {
        let whole = u128::from(STANDARD_AMOUNT) * u128::from(ROOM_TEMPERATURE);
        let n = u128::from(pa) * whole * u128::from(volume);
        n.div_ceil(STANDARD_PA * 1000 * u128::from(temperature.max(1))) as u64
    }

    /// `gas`'s part of it, in thousandths.
    pub fn permille(&self, gas: Gas) -> u16 {
        share(1000, self.amounts[gas.index()], self.total()) as u16
    }

    /// Put `more` in with it.
    pub fn add(&mut self, more: Gases) {
        for (a, b) in self.amounts.iter_mut().zip(more.amounts) {
            *a += b;
        }
        self.heat += more.heat;
    }

    /// Take out what `part` of `whole` of it is, all of it when they are
    /// equal.
    pub fn take(&mut self, part: u64, whole: u64) -> Gases {
        let part = part.min(whole);
        let out = Gases {
            amounts: self.amounts.map(|n| share(n, part, whole)),
            heat: share(self.heat, part, whole),
        };
        for (a, b) in self.amounts.iter_mut().zip(out.amounts) {
            *a -= b;
        }
        self.heat -= out.heat;
        out
    }

    /// Take `n` of it out, of each kind as much as there is of it, or of
    /// `only` one.
    pub fn take_amount(&mut self, n: u64, only: Option<Gas>) -> Gases {
        let total = self.total();
        let Some(gas) = only else {
            return match total {
                0 => Gases::default(),
                total => self.take(n, total),
            };
        };
        let mut out = Gases::default();
        let there = &mut self.amounts[gas.index()];
        let n = n.min(*there);
        *there -= n;
        out.amounts[gas.index()] = n;
        out.heat = share(self.heat, n, total);
        self.heat -= out.heat;
        out
    }

    /// `n` of good air at room temperature.
    pub fn fresh(n: u64) -> Gases {
        let mut out = Gases::default();
        let oxygen = share(n, u64::from(STANDARD_O2), u64::from(STANDARD_AMOUNT));
        out.amounts[Gas::O2.index()] = oxygen;
        out.amounts[Gas::N2.index()] = n - oxygen;
        out.heat = n * u64::from(ROOM_TEMPERATURE);
        out
    }

    /// Turn its carbon dioxide into oxygen.
    pub fn clean(&mut self) {
        let stale = std::mem::take(&mut self.amounts[Gas::CO2.index()]);
        self.amounts[Gas::O2.index()] += stale;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::atmosphere::GasMix;

    fn air(tiles: u64) -> Gases {
        let mix = GasMix::standard();
        let amounts = mix.amounts.map(|n| u64::from(n) * tiles);
        let heat = amounts.iter().sum::<u64>() * u64::from(mix.temperature);
        Gases { amounts, heat }
    }

    #[test]
    fn a_tile_of_air_in_half_the_room_has_twice_the_pressure() {
        let gas = air(1);
        assert_eq!(gas.pressure_pa(1000), 101_325);
        assert_eq!(gas.pressure_pa(500), 202_650);
        let n = Gases::amount_for(202_650, 500, gas.temperature());
        assert_eq!(n, gas.total());
        assert_eq!(gas.permille(Gas::O2), 210);
    }

    #[test]
    fn one_gas_is_taken_out_alone_and_cleaned() {
        let mut gas = Gases::fresh(1000);
        assert_eq!(gas.amounts, [210, 790, 0]);
        let out = gas.take_amount(500, Some(Gas::O2));
        assert_eq!((out.amounts, gas.amounts), ([210, 0, 0], [0, 790, 0]));
        assert_eq!(out.temperature(), u64::from(ROOM_TEMPERATURE));
        let mut stale = Gases {
            amounts: [1, 2, 3],
            heat: 6,
        };
        stale.clean();
        assert_eq!(stale.amounts, [4, 2, 0]);
    }

    #[test]
    fn what_is_taken_out_and_put_back_is_all_there() {
        let whole = air(3);
        let mut left = whole;
        let mut out = left.take_amount(1_234_567, None);
        assert_eq!(left.total() + out.total(), whole.total());
        out.add(left.take_amount(5, Some(Gas::O2)));
        out.add(left.take(7, 7));
        assert_eq!((left, out), (Gases::default(), whole));
        assert_eq!(left.take_amount(5, None), Gases::default());
    }
}
