//! Air drawn off a tile into a pipe and let out of one.

use super::{Atmosphere, Gas, STANDARD_AMOUNT};
use crate::game::pipes::Gases;

impl Atmosphere {
    /// Take up to `n` of the air of tile (x, y), of each gas as much as
    /// there is of it, or `only` one, with its heat. Like breathing, it leaves the
    /// spreading to the mixing pass.
    pub fn draw(&mut self, x: u16, y: u16, n: u64, only: Option<Gas>) -> Gases {
        let Some(idx) = self.idx(x, y) else {
            return Gases::default();
        };
        let mut here = self.gases_at(idx);
        let out = here.take_amount(n, only);
        self.put(idx, here);
        out
    }

    /// Let `gas` out on tile (x, y), which must hold air.
    pub fn pour(&mut self, x: u16, y: u16, gas: Gases) {
        if let Some(idx) = self.idx(x, y) {
            let mut here = self.gases_at(idx);
            here.add(gas);
            self.put(idx, here);
            // Much at once is felt as wind; the rest spreads by mixing.
            self.dirty |= gas.total() > u64::from(STANDARD_AMOUNT / 25);
        }
    }

    fn gases_at(&self, idx: usize) -> Gases {
        Gases {
            amounts: self.gas_at(idx).amounts.map(u64::from),
            heat: self.back_energy[idx],
        }
    }

    fn put(&mut self, idx: usize, gas: Gases) {
        for (row, n) in self.amounts.iter_mut().zip(gas.amounts) {
            row[idx] = u32::try_from(n).unwrap_or(u32::MAX);
        }
        self.back_energy[idx] = gas.heat;
        self.temperatures[idx] = match gas.total() {
            0 => 0,
            _ => gas.temperature() as u32,
        };
        self.heat_unsettled = true;
        self.stray_air |= self.air.may_be_solid(idx);
        self.mix_at(idx);
    }
}
