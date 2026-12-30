//! Atmosphere simulation: per-tile air and temperature, gas-mix shaped.
//! Pure simulation, no rendering (AGENTS.md Rule #1).
//!
//! The types live here; one step's maths in `step.rs`, over the tiles that
//! hold air (`air_tiles.rs`), with less room and narrower ways in where a
//! wall fills part of one (`shaped.rs`); each gas mixing on
//! its own, a slower pass, in `mixing/`; heat made (fires) and lost (the
//! hull's pull toward room temperature) in `heat.rs`; scrubbers and oxygen
//! generators in `life_support/`; air going into pipes and out in `piped.rs`; tests in `tests.rs`.

use crate::game::world::{TileKind, TileMap};
use serde::{Deserialize, Serialize};

mod air_tiles;
mod heat;
pub mod life_support;
mod mixing;
mod piped;
mod shaped;
mod step;

use air_tiles::AirTiles;
pub use heat::{COOL_EVERY, COOL_SHARE};
use mixing::MixMarks;
pub use mixing::{mix_across, mix_step, MIX_INTERVAL};
pub use shaped::{air_passes, is_open_to_space};
pub use step::{atmosphere_step, atmosphere_step_covered, exchange_across};

/// A gas. Air is oxygen and nitrogen; people breathe oxygen out as carbon
/// dioxide (`crate::game::medical`), and life support scrubs it and makes
/// oxygen again ([`life_support`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Gas {
    O2,
    N2,
    CO2,
}

/// All gas variants in a fixed order: the order of [`GasMix::amounts`]
/// and [`Atmosphere::amounts`].
pub const GAS_ALL: [Gas; GAS_COUNT] = [Gas::O2, Gas::N2, Gas::CO2];

/// Number of gas species.
pub const GAS_COUNT: usize = 3;

/// Oxygen in standard air, in the same units as [`STANDARD_AMOUNT`]: 21%.
pub const STANDARD_O2: u32 = 210_000;

/// Atmosphere tick interval: how many game ticks between atmosphere steps.
/// Default is 1 (every tick). Changing this constant is the only edit needed
/// to run the atmosphere every N ticks.
pub const ATMOS_TICK_INTERVAL: u64 = 1;

impl Gas {
    /// All gas variants for iteration.
    pub const ALL: &'static [Gas] = &GAS_ALL;

    /// Its place in [`GAS_ALL`] and in every per-gas array.
    pub const fn index(self) -> usize {
        match self {
            Gas::O2 => 0,
            Gas::N2 => 1,
            Gas::CO2 => 2,
        }
    }
}

/// Room temperature, in hundredths of a kelvin: what gas made on an empty
/// tile comes out at.
pub const ROOM_TEMPERATURE: u32 = 29_315;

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

    /// Create a standard air mix at 20 °C: [`STANDARD_AMOUNT`] in all,
    /// 21% oxygen and the rest nitrogen.
    pub fn standard() -> Self {
        let mut amounts = [0; GAS_COUNT];
        amounts[Gas::O2.index()] = STANDARD_O2;
        amounts[Gas::N2.index()] = STANDARD_AMOUNT - STANDARD_O2;
        Self {
            amounts,
            temperature: ROOM_TEMPERATURE,
        }
    }

    /// How much of `gas` there is.
    pub fn amount(&self, gas: Gas) -> u32 {
        self.amounts[gas.index()]
    }

    /// The pressure of `gas` alone, in pascals: its share of
    /// [`Self::pressure_pa`]. Empty mix gives 0.
    pub fn partial_pa(&self, gas: Gas) -> u64 {
        self.partial_of(self.pressure_pa(), gas)
    }

    /// [`Self::partial_pa`], with [`Self::pressure_pa`] already worked out.
    pub fn partial_of(&self, pressure_pa: u64, gas: Gas) -> u64 {
        let total = self.total();
        if total == 0 {
            return 0;
        }
        (u128::from(pressure_pa) * u128::from(self.amount(gas)) / u128::from(total)) as u64
    }
}

/// Standard amount: one tile of air at 101.325 kPa and 293.15 K.
pub const STANDARD_AMOUNT: u32 = 1_000_000;

/// Steps the air takes each time the atmosphere runs. One step can only
/// carry air to the next tile, and moving more in one would overshoot, so
/// faster air takes more steps.
pub const STEPS_PER_RUN: u64 = 4;

/// Flow divisor: each step moves 1/FLOW_DIVISOR of the equalising amount,
/// so at most 1/8 of a tile's air to each neighbour. At 4 the air of a
/// checkerboard evens out in one step; any lower it would overshoot.
pub const FLOW_DIVISOR: u64 = 4;

/// Each step a tile loses 1 in this of its air to each Space neighbour. At
/// 4, a tile with Space on every side loses it all and never more.
pub const LEAK_DIVISOR: u64 = 4;

/// Each step moves 1 in this of the heat between two neighbours: a
/// sixteenth in all each run. Heat through still air is slow; moving air
/// carries most of it.
pub const HEAT_DIVISOR: u64 = 16 * STEPS_PER_RUN;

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
    /// Temperatures: one Vec of `width * height` u32 values. Change them
    /// through [`Self::set_mix`] or [`Self::add_heat`], never directly,
    /// or the hull may never cool them (`heat_unsettled`).
    pub temperatures: Vec<u32>,
    /// Back buffers for amounts (same shape as `amounts`).
    back_amounts: Vec<Vec<u32>>,
    /// Back buffer for temperatures (same shape as `temperatures`).
    back_temperatures: Vec<u32>,
    /// Back buffer for energy tracking (E = n * T per tile).
    back_energy: Vec<u64>,
    /// The tile map's `air_generation` last processed. Used to skip steps when the tile map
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
    /// Where the gases may not be evenly mixed: the tiles
    /// something changed since the last mixing pass, and those the pass
    /// moved gas on ([`mix_step`]). Everywhere else, no two neighbours
    /// differ enough for a pass to move anything. Breathing and life
    /// support set only this, not `dirty`, so they don't wake the pressure
    /// step. Never saved: a loaded atmosphere mixes everywhere once, which
    /// moves nothing where the gases were already even.
    #[serde(skip)]
    mix_marks: MixMarks,
    /// The tile map's `air_generation` the last mixing pass saw.
    #[serde(skip)]
    mix_gen: u64,
    /// Which tiles hold air and what each touches, found again when the
    /// tiles change.
    #[serde(skip)]
    air: AirTiles,
    /// Air may have been put on a tile that holds none: the next step
    /// clears those. Set by whatever puts air on a tile not known to hold
    /// it, and on load.
    #[serde(skip, default = "not_known")]
    stray_air: bool,
    /// Whether some tile may be far enough from room temperature for the
    /// hull to cool it (`heat.rs`): set by heat made here or crossing in,
    /// and on load; cleared when a cooling finds every tile close. Tiles
    /// only leave room temperature that way, so while it is clear cooling
    /// can skip the level and change nothing. Never saved.
    #[serde(skip, default = "not_known")]
    heat_unsettled: bool,
}

/// [`Atmosphere::heat_unsettled`] and [`Atmosphere::stray_air`] for one
/// read from a save: not known, so they may be.
fn not_known() -> bool {
    true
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
            mix_marks: MixMarks::new(size, false),
            mix_gen: 0,
            air: AirTiles::default(),
            stray_air: false,
            heat_unsettled: false,
        }
    }

    /// An atmosphere where every air-holding tile inside the inclusive
    /// rectangle `min..=max` (a station's hull), and every shut door, starts at STANDARD_AMOUNT of
    /// Air at 29315, and every other tile is empty.
    pub fn new_filled_in(tile_map: &TileMap, min: (u16, u16), max: (u16, u16)) -> Self {
        let mut atmos = Self::new(tile_map.width(), tile_map.height());
        let width = tile_map.width() as usize;
        let height = tile_map.height() as usize;

        for y in usize::from(min.1)..=usize::from(max.1) {
            for x in usize::from(min.0)..=usize::from(max.0) {
                if (x < width) && (y < height) && starts_with_air(tile_map, x as u16, y as u16) {
                    atmos.fill_standard(y * width + x);
                }
            }
        }
        atmos.thin_shaped(tile_map);
        atmos.dirty = true;
        atmos
    }

    /// Standard air (as in the demo station) in every tile of `tile_map`
    /// that holds air, and in its shut doors. For a sealed hull, such as the demo shuttle.
    pub fn new_filled(tile_map: &TileMap) -> Self {
        let mut atmos = Self::new(tile_map.width(), tile_map.height());
        let width = tile_map.width() as usize;
        for y in 0..tile_map.height() {
            for x in 0..tile_map.width() {
                if starts_with_air(tile_map, x, y) {
                    atmos.fill_standard(y as usize * width + x as usize);
                }
            }
        }
        atmos.thin_shaped(tile_map);
        atmos.dirty = true;
        atmos
    }

    /// Standard air on tile `idx`.
    fn fill_standard(&mut self, idx: usize) {
        let air = GasMix::standard();
        for (row, amount) in self.amounts.iter_mut().zip(air.amounts) {
            row[idx] = amount;
        }
        self.temperatures[idx] = air.temperature;
        self.back_energy[idx] = air.total() * u64::from(air.temperature);
    }

    /// Turn up to `want` of `from` on tile (x, y) into as much `to`, as
    /// breathing does: the amount and the energy stay as they were. This
    /// and [`Self::add_gas`] and [`Self::take_gas`] leave the spreading to
    /// the mixing pass ([`mix_step`]), not the pressure step.
    /// Returns how much was turned.
    pub fn convert_gas(&mut self, x: u16, y: u16, from: Gas, to: Gas, want: u32) -> u32 {
        let Some(idx) = self.idx(x, y) else {
            return 0;
        };
        let room = u32::MAX - self.amounts[to.index()][idx];
        let n = want.min(self.amounts[from.index()][idx]).min(room);
        self.amounts[from.index()][idx] -= n;
        self.amounts[to.index()][idx] += n;
        if n > 0 {
            self.mix_at(idx);
        }
        n
    }

    /// Add up to `want` of `gas` to tile (x, y), at the tile's temperature
    /// (room temperature on an empty tile). Returns how much was added.
    pub fn add_gas(&mut self, x: u16, y: u16, gas: Gas, want: u32) -> u32 {
        let Some(idx) = self.idx(x, y) else {
            return 0;
        };
        let n = want.min(u32::MAX - self.amounts[gas.index()][idx]);
        if n == 0 {
            return 0;
        }
        if self.mix(x, y).total() == 0 {
            self.temperatures[idx] = ROOM_TEMPERATURE;
        }
        self.amounts[gas.index()][idx] += n;
        let heat = u64::from(n) * u64::from(self.temperatures[idx]);
        self.back_energy[idx] = self.back_energy[idx].saturating_add(heat);
        self.stray_air |= self.air.may_be_solid(idx);
        self.mix_at(idx);
        n
    }

    /// Take up to `want` of `gas` from tile (x, y), with its share of the
    /// tile's energy. Returns how much was taken.
    pub fn take_gas(&mut self, x: u16, y: u16, gas: Gas, want: u32) -> u32 {
        let Some(idx) = self.idx(x, y) else {
            return 0;
        };
        let n = want.min(self.amounts[gas.index()][idx]);
        if n == 0 {
            return 0;
        }
        self.amounts[gas.index()][idx] -= n;
        let heat = u64::from(n) * u64::from(self.temperatures[idx]);
        self.back_energy[idx] = self.back_energy[idx].saturating_sub(heat);
        if self.mix(x, y).total() == 0 {
            self.temperatures[idx] = 0;
            self.back_energy[idx] = 0;
        }
        self.mix_at(idx);
        n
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
            mix_marks: MixMarks::new(size, true),
            mix_gen: 0,
            air: AirTiles::default(),
            stray_air: true,
            heat_unsettled: true,
        }
    }

    /// What is still to do over `tile_map`, for a save: whether the
    /// pressure step would move anything (not [`Self::settled`]), and
    /// whether the gases may need mixing. Breathing, life support and the
    /// mixing pass leave small pressure differences the pressure step only
    /// evens out when something wakes it, so a load must wake exactly what
    /// was awake ([`Self::resume`]).
    pub fn pending(&self, tile_map: &TileMap) -> (bool, bool) {
        let mixing = self.mix_marks.any() || self.mix_gen != tile_map.air_generation();
        (!self.settled(tile_map), mixing)
    }

    /// After a load: the steps still to do, as [`Self::pending`] gave them,
    /// over `tile_map` as it is now.
    pub fn resume(&mut self, tile_map: &TileMap, moving: bool, mixing: bool) {
        self.tile_map_gen = tile_map.air_generation();
        self.mix_gen = tile_map.air_generation();
        self.dirty = moving;
        self.mix_marks = MixMarks::new(self.temperatures.len(), mixing);
    }

    /// Copy the amounts and temperatures in `span` to the back buffers:
    /// what a pass reads as the state at its start.
    fn snapshot(&mut self, span: std::ops::Range<usize>) {
        for (back, now) in self.back_amounts.iter_mut().zip(&self.amounts) {
            back[span.clone()].copy_from_slice(&now[span.clone()]);
        }
        self.back_temperatures[span.clone()].copy_from_slice(&self.temperatures[span]);
    }

    /// Tile `idx` may differ from its neighbours now: the next mixing pass
    /// looks there.
    fn mix_at(&mut self, idx: usize) {
        self.mix_marks.mark(idx, usize::from(self.width));
    }

    /// Anywhere may differ now: the next mixing pass looks everywhere.
    fn mix_everywhere(&mut self) {
        self.mix_marks.mark_all();
    }

    /// Whether the air over `tile_map` is settled: the last step moved no
    /// air or heat and the tiles have not changed since, so the next step
    /// will not move any either (it skips itself).
    pub fn settled(&self, tile_map: &TileMap) -> bool {
        !self.dirty && self.tile_map_gen == tile_map.air_generation()
    }

    /// Get the GasMix at (x, y). Out of bounds returns empty.
    pub fn mix(&self, x: u16, y: u16) -> GasMix {
        self.idx(x, y)
            .map_or(GasMix::empty(), |idx| self.gas_at(idx))
    }

    /// [`Self::mix`] of tile `idx`, row-major, which must be on the level.
    pub fn gas_at(&self, idx: usize) -> GasMix {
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
        // The air changed, so a settled atmosphere must step again, and
        // may now be away from room temperature.
        self.dirty = true;
        self.heat_unsettled = true;
        self.stray_air |= self.air.may_be_solid(idx);
        self.mix_at(idx);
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
/// Wall, closed Door, sealed Airlock, Space do not (the shut doors keep the air
/// that was in them, `keeps_air`). A wall that fills only part of its tile
/// does, in the rest ([`air_passes`] says where to).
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
    !tile_map.is_blocked(x, y) || tile_map.shape(x, y).is_some()
}

/// Whether a tile of `kind` keeps the air in it while it is shut: no air
/// passes a closed door or a sealed airlock ([`holds_air`] is false), but what
/// is in the doorway stays there until it opens.
pub(crate) fn keeps_air(kind: TileKind) -> bool {
    matches!(kind, TileKind::Door | TileKind::Airlock)
}

/// Whether a tile starts with air in it where a hull is filled: those that
/// hold air, and shut doors and airlocks. Not the open part of a slanted
/// hull corner, which is out in space.
fn starts_with_air(tile_map: &TileMap, x: u16, y: u16) -> bool {
    if tile_map.shape(x, y).is_some() && is_open_to_space(tile_map, x, y) {
        return false;
    }
    holds_air(tile_map, x, y) || tile_map.tile(x, y).is_some_and(keeps_air)
}

#[cfg(test)]
mod tests;
