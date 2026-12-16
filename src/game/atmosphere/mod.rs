//! Atmosphere simulation: per-tile air and temperature, gas-mix shaped.
//! Pure simulation, no rendering (AGENTS.md Rule #1).
//!
//! The types live here; one step's maths in `step.rs`; tests in `tests.rs`.

use crate::game::world::{TileKind, TileMap};
use serde::{Deserialize, Serialize};

mod step;

pub use step::{atmosphere_step, atmosphere_step_covered, exchange_across};

/// A gas species. Currently only Air, but shaped for O2/N2/CO2 later.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gas {
    Air,
}

/// All gas variants in a fixed order.
pub const GAS_ALL: [Gas; GAS_COUNT] = [Gas::Air];

/// Number of gas species.
pub const GAS_COUNT: usize = 1;

/// Atmosphere tick interval: how many game ticks between atmosphere steps.
/// Default is 1 (every tick). Changing this constant is the only edit needed
/// to run the atmosphere every N ticks.
pub const ATMOS_TICK_INTERVAL: u64 = 1;

impl Gas {
    /// All gas variants for iteration.
    pub const ALL: &'static [Gas] = &GAS_ALL;
}

/// One tile's gas mixture and temperature.
///
/// `amounts` are in fixed units per gas.
/// `temperature` is in **hundredths of a kelvin** (20 °C = 29315).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GasMix {
    pub amounts: [u32; GAS_COUNT],
    pub temperature: u32,
}

impl GasMix {
    /// Total amount across all gases.
    pub fn total(&self) -> u64 {
        let mut sum = 0u64;
        for &amt in &self.amounts {
            sum += amt as u64;
        }
        sum
    }

    /// Pressure in pascals.
    ///
    /// `pressure_pa = total × temperature × 101_325 / (STANDARD_AMOUNT × 29_315)`,
    /// in `u64` maths. Empty mix gives 0.
    pub fn pressure_pa(&self) -> u64 {
        let total = self.total();
        if total == 0 {
            return 0;
        }
        // Use u128 for intermediate to avoid overflow.
        let num = total as u128 * self.temperature as u128 * 101_325;
        let den = (STANDARD_AMOUNT as u128) * 29_315;
        (num / den) as u64
    }

    /// Create an empty GasMix.
    pub fn empty() -> Self {
        Self {
            amounts: [0; GAS_COUNT],
            temperature: 0,
        }
    }

    /// Create a standard air mix at 20 °C.
    pub fn standard() -> Self {
        Self {
            amounts: [STANDARD_AMOUNT; GAS_COUNT],
            temperature: 29_315,
        }
    }
}

/// Standard amount: one tile of air at 101.325 kPa and 293.15 K.
pub const STANDARD_AMOUNT: u32 = 1_000_000;

/// Flow divisor: each step moves 1/FLOW_DIVISOR of the equalising amount.
pub const FLOW_DIVISOR: u64 = 8;

/// Atmosphere resource: structure-of-arrays for per-tile gas amounts and temperature.
///
/// Each array is `width * height` long, row-major (y outer, x inner).
/// Back buffers of the same shape are reused every step: no allocation per step.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Atmosphere {
    width: u16,
    height: u16,
    /// Per-gas amounts: one Vec per gas, each `width * height` long.
    pub amounts: Vec<Vec<u32>>,
    /// Temperatures: one Vec of `width * height` u32 values.
    pub temperatures: Vec<u32>,
    /// Back buffers for amounts (same shape as `amounts`).
    back_amounts: Vec<Vec<u32>>,
    /// Back buffer for temperatures (same shape as `temperatures`).
    back_temperatures: Vec<u32>,
    /// Back buffer for energy tracking (E = n * T per tile).
    back_energy: Vec<u64>,
    /// Tile map generation last processed. Used to skip steps when the tile map
    /// (door/wall states) hasn't changed and no air is moving.
    #[serde(skip)]
    tile_map_gen: u64,
    /// True if air moved during the last step or the tile map changed since.
    /// When false, `atmosphere_step` is a no-op.
    #[serde(skip)]
    dirty: bool,
    /// When true, the early-exit optimization is disabled (for testing and
    /// benchmarks).
    #[serde(skip)]
    disable_early_exit: bool,
}

impl Atmosphere {
    /// Create a new empty atmosphere for the given map dimensions.
    pub fn new(width: u16, height: u16) -> Self {
        let size = (width as usize) * (height as usize);
        Self {
            width,
            height,
            amounts: vec![vec![0u32; size]; GAS_COUNT],
            temperatures: vec![0u32; size],
            back_amounts: vec![vec![0u32; size]; GAS_COUNT],
            back_temperatures: vec![0u32; size],
            back_energy: vec![0u64; size],
            tile_map_gen: 0,
            dirty: false,
            disable_early_exit: false,
        }
    }

    /// An atmosphere where every air-holding tile inside the inclusive
    /// rectangle `min..=max` (a station's hull) starts at STANDARD_AMOUNT of
    /// Air at 29315, and every other tile is empty.
    pub fn new_filled_in(tile_map: &TileMap, min: (u16, u16), max: (u16, u16)) -> Self {
        let mut atmos = Self::new(tile_map.width(), tile_map.height());
        let width = tile_map.width() as usize;
        let height = tile_map.height() as usize;

        for y in usize::from(min.1)..=usize::from(max.1) {
            for x in usize::from(min.0)..=usize::from(max.0) {
                if (x < width) && (y < height) && holds_air(tile_map, x as u16, y as u16) {
                    let idx = y * width + x;
                    atmos.amounts[0][idx] = STANDARD_AMOUNT;
                    atmos.temperatures[idx] = 29_315;
                    atmos.back_energy[idx] = (STANDARD_AMOUNT as u64) * 29_315;
                }
            }
        }
        atmos.dirty = true;
        atmos
    }

    /// Standard air (as in the demo station) in every tile of `tile_map`
    /// that holds air. For a sealed hull, such as the demo shuttle.
    pub fn new_filled(tile_map: &TileMap) -> Self {
        let mut atmos = Self::new(tile_map.width(), tile_map.height());
        let width = tile_map.width() as usize;
        for y in 0..tile_map.height() {
            for x in 0..tile_map.width() {
                if holds_air(tile_map, x, y) {
                    let idx = y as usize * width + x as usize;
                    atmos.amounts[0][idx] = STANDARD_AMOUNT;
                    atmos.temperatures[idx] = 29_315;
                    atmos.back_energy[idx] = (STANDARD_AMOUNT as u64) * 29_315;
                }
            }
        }
        atmos.dirty = true;
        atmos
    }

    /// Mark the atmosphere as dirty so the next step will process it.
    /// Call this when the tile map changes (door opens/closes, wall built/deconstructed)
    /// in a way that affects which tiles hold air.
    pub fn notify_tile_change(&mut self) {
        self.dirty = true;
    }

    /// Disable the early-exit optimization for testing and benchmarks.
    /// When disabled, `atmosphere_step` will process every tile every step
    /// regardless of whether the tile map or atmosphere state changed.
    pub fn disable_early_exit(&mut self) {
        self.disable_early_exit = true;
    }

    /// Get the index for (x, y) in row-major order.
    fn idx(&self, x: u16, y: u16) -> Option<usize> {
        if x >= self.width || y >= self.height {
            return None;
        }
        Some((y as usize) * (self.width as usize) + (x as usize))
    }

    /// Create an Atmosphere from saved component parts (for save/load).
    pub fn from_parts(
        width: u16,
        height: u16,
        amounts: Vec<Vec<u32>>,
        temperatures: Vec<u32>,
        energy: Vec<u64>,
    ) -> Self {
        let size = (width as usize) * (height as usize);
        // Use saved energy if provided and correct size, otherwise rebuild from amounts*temperatures
        let back_energy = if energy.len() == size {
            energy
        } else {
            let mut back_energy = vec![0u64; size];
            for idx in 0..size {
                let total: u64 = amounts.iter().map(|row| row[idx] as u64).sum();
                if total > 0 {
                    back_energy[idx] = total * temperatures[idx] as u64;
                }
            }
            back_energy
        };
        Self {
            width,
            height,
            amounts,
            temperatures,
            back_amounts: vec![vec![0u32; size]; GAS_COUNT],
            back_temperatures: vec![0u32; size],
            back_energy,
            tile_map_gen: 0,
            dirty: true,
            disable_early_exit: false,
        }
    }

    /// Whether the air over `tile_map` is settled: the last step moved no
    /// air or heat and the tiles have not changed since, so the next step
    /// will not move any either (it skips itself).
    pub fn settled(&self, tile_map: &TileMap) -> bool {
        !self.dirty && self.tile_map_gen == tile_map.generation()
    }

    /// Get the GasMix at (x, y). Out of bounds returns empty.
    pub fn mix(&self, x: u16, y: u16) -> GasMix {
        let Some(idx) = self.idx(x, y) else {
            return GasMix::empty();
        };
        let mut amounts = [0u32; GAS_COUNT];
        for (a, src_row) in amounts.iter_mut().zip(self.amounts.iter()) {
            *a = src_row[idx];
        }
        GasMix {
            amounts,
            temperature: self.temperatures[idx],
        }
    }

    /// Get the energy buffer (E = n * T per tile) for saving.
    pub fn energy(&self) -> &[u64] {
        &self.back_energy
    }

    /// Set the GasMix at (x, y) and wake the atmosphere, so the next step
    /// spreads it even if the air had settled. Out of bounds returns Err.
    pub fn set_mix(&mut self, x: u16, y: u16, mix: GasMix) -> Result<(), &'static str> {
        let Some(idx) = self.idx(x, y) else {
            return Err("out of bounds");
        };
        for (dst_row, src_val) in self.amounts.iter_mut().zip(mix.amounts.iter()) {
            dst_row[idx] = *src_val;
        }
        self.temperatures[idx] = mix.temperature;
        let total: u64 = mix.amounts.iter().map(|&v| v as u64).sum();
        if total > 0 {
            self.back_energy[idx] = total * mix.temperature as u64;
        } else {
            self.back_energy[idx] = 0;
        }
        // The air changed, so a settled atmosphere must step again.
        self.dirty = true;
        Ok(())
    }

    /// Width of the atmosphere grid.
    pub fn width(&self) -> u16 {
        self.width
    }

    /// Height of the atmosphere grid.
    pub fn height(&self) -> u16 {
        self.height
    }
}

/// Whether a tile holds air.
///
/// A tile holds air if it's in bounds, not Space, and not blocked by `tile_map.is_blocked`.
/// So: Floor, Subfloor, Ground, Machine, Storage, open Door, unsealed Airlock hold air.
/// Wall, closed Door, sealed Airlock, Space do not.
pub fn holds_air(tile_map: &TileMap, x: u16, y: u16) -> bool {
    if !tile_map.in_bounds(x, y) {
        return false;
    }
    let Some(tile) = tile_map.tile(x, y) else {
        return false;
    };
    if tile == TileKind::Space {
        return false;
    }
    !tile_map.is_blocked(x, y)
}

#[cfg(test)]
mod tests;
