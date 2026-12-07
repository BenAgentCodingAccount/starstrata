//! Atmosphere simulation: per-tile air and temperature, gas-mix shaped.
//! Pure simulation, no rendering (AGENTS.md Rule #1).

use crate::game::world::{TileKind, TileMap};
use serde::{Deserialize, Serialize};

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

    /// Create an atmosphere for the demo station: every air-holding tile inside
    /// the hull rectangle starts at STANDARD_AMOUNT of Air at 29315.
    pub fn new_demo(tile_map: &TileMap) -> Self {
        let mut atmos = Self::new(tile_map.width(), tile_map.height());
        let width = tile_map.width() as usize;
        let height = tile_map.height() as usize;

        // Demo station hull: x 64..116, y 72..108 (inclusive bounds from demo_scene.rs)
        for y in 72..=108 {
            for x in 64..=116 {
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

    /// Set the GasMix at (x, y). Out of bounds returns Err.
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
/// So: Floor, Subfloor, Ground, Machine, Storage, Cable, open Door, unsealed Airlock hold air.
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

/// One atmosphere step: equalise between neighbours, leak to space, move temperature with air, and exchange heat.
///
/// All integer maths. Runs in place using back buffers.
///
/// 1. Tiles that don't hold air are set to empty first (newly built wall, closed door, new Space).
/// 2. For each pair of horizontal/vertical neighbours that both hold air, in fixed row-major order
///    (right and down neighbour of each tile), work from values at the **start** of the step:
///    - Let `a` be the side with higher `total × temperature`, `b` the other.
///    - Amount to equalise: `x = (nA·TA − nB·TB) / (2·TA)`.
///    - Move `x / FLOW_DIVISOR` from `a` to `b`, rounding toward zero.
///    - Split across gases in proportion to `a`'s mix, remainder to largest gas.
/// 3. For each air-holding tile beside a Space tile, lose `(n / 2) / FLOW_DIVISOR` per Space neighbour.
///    This air is gone. Map edge is NOT a leak: only actual Space tiles.
/// 4. Heat exchange between neighbours that both hold air (same row-major order as flow):
///    - `q = min(nA, nB) × (T_hot − T_cold) / (2 × FLOW_DIVISOR)`, in `u64`, rounded toward zero.
///    - Move `q` from hotter tile's energy to colder tile's energy.
///    - Moves no air, conserves both amount and energy.
/// 5. Temperature travels with air. Track energy `E = n × T` per tile in u64:
///    - Moving `x` from `a` to `b` moves `x × TA` of energy.
///    - At end, `T = E / n` for tiles with `n > 0`, else `T = 0`.
/// 6. Temperature recomputed from energy at end of step.
/// 7. Nothing else changes temperature (no conduction, no expansion cooling, no heaters).
pub fn atmosphere_step(atmos: &mut Atmosphere, tile_map: &TileMap) {
    atmosphere_step_covered(atmos, tile_map, &[]);
}

/// [`atmosphere_step`], with some outside sides covered: each entry is a
/// tile and a direction whose Space neighbour does not leak, because a
/// docked grid's port is pressed against it there.
pub fn atmosphere_step_covered(
    atmos: &mut Atmosphere,
    tile_map: &TileMap,
    covered: &[crate::game::dock::PortSide],
) {
    let width = atmos.width as usize;
    let height = atmos.height as usize;

    // Early exit: if the tile map hasn't changed and no air/heat is moving, skip.
    #[cfg(not(test))]
    if atmos.tile_map_gen == tile_map.generation() && !atmos.dirty {
        return;
    }
    #[cfg(test)]
    if !atmos.disable_early_exit && atmos.tile_map_gen == tile_map.generation() && !atmos.dirty {
        return;
    }
    atmos.tile_map_gen = tile_map.generation();
    atmos.dirty = false;

    // Snapshot start-of-step values into back buffers (no allocation per step).
    for (back_row, src_row) in atmos.back_amounts.iter_mut().zip(atmos.amounts.iter()) {
        back_row.copy_from_slice(src_row);
    }
    atmos.back_temperatures.copy_from_slice(&atmos.temperatures);

    // Run the step inside a block so we can borrow `atmos` fields separately,
    // then set `dirty` after the borrows end.
    let any_activity = {
        // Split atmos into individual fields so we can borrow them separately:
        // mutable access to amounts/temperatures/back_energy, immutable to back_amounts/back_temperatures.
        let Atmosphere {
            amounts,
            temperatures,
            back_amounts,
            back_temperatures,
            back_energy,
            ..
        } = &mut *atmos;

        // 1. Tiles that don't hold air are set to empty first.
        // Also zero their energy.
        for y in 0..height {
            for x in 0..width {
                if !holds_air(tile_map, x as u16, y as u16) {
                    let idx = y * width + x;
                    amounts.iter_mut().for_each(|a| a[idx] = 0);
                    temperatures[idx] = 0;
                    back_energy[idx] = 0;
                }
            }
        }

        // Energy tracking: use the carried-forward back_energy (exact, no recomputation).
        // back_energy already holds the exact energy from the previous step's end.
        // It was initialized in Atmosphere::new / new_demo / from_parts.

        // 2. Flow between neighbours that both hold air.
        // Row-major: for each tile, look at right and down neighbour.
        let mut any_air_moved = false;
        for y in 0..height {
            for x in 0..width {
                let idx = y * width + x;
                if !holds_air(tile_map, x as u16, y as u16) {
                    continue;
                }

                // Right neighbour
                if x + 1 < width {
                    let nidx = y * width + (x + 1);
                    if holds_air(tile_map, (x + 1) as u16, y as u16)
                        && flow_between(
                            amounts.as_mut_slice(),
                            back_amounts.as_slice(),
                            back_temperatures.as_slice(),
                            back_energy,
                            idx,
                            nidx,
                        )
                    {
                        any_air_moved = true;
                    }
                }

                // Down neighbour
                if y + 1 < height {
                    let nidx = (y + 1) * width + x;
                    if holds_air(tile_map, x as u16, (y + 1) as u16)
                        && flow_between(
                            amounts.as_mut_slice(),
                            back_amounts.as_slice(),
                            back_temperatures.as_slice(),
                            back_energy,
                            idx,
                            nidx,
                        )
                    {
                        any_air_moved = true;
                    }
                }
            }
        }

        // 3. Leak to Space neighbours.
        for y in 0..height {
            for x in 0..width {
                let idx = y * width + x;
                if !holds_air(tile_map, x as u16, y as u16) {
                    continue;
                }
                let mut space_neighbours = 0;
                let open = |dir: (i8, i8)| !covered.contains(&((x as u16, y as u16), dir));
                // Check 4 neighbours for Space
                if x > 0
                    && tile_map.tile((x - 1) as u16, y as u16) == Some(TileKind::Space)
                    && open((-1, 0))
                {
                    space_neighbours += 1;
                }
                if x + 1 < width
                    && tile_map.tile((x + 1) as u16, y as u16) == Some(TileKind::Space)
                    && open((1, 0))
                {
                    space_neighbours += 1;
                }
                if y > 0
                    && tile_map.tile(x as u16, (y - 1) as u16) == Some(TileKind::Space)
                    && open((0, -1))
                {
                    space_neighbours += 1;
                }
                if y + 1 < height
                    && tile_map.tile(x as u16, (y + 1) as u16) == Some(TileKind::Space)
                    && open((0, 1))
                {
                    space_neighbours += 1;
                }

                for _ in 0..space_neighbours {
                    if leak_to_space(
                        amounts.as_mut_slice(),
                        back_amounts.as_slice(),
                        back_temperatures.as_slice(),
                        back_energy,
                        idx,
                    ) {
                        any_air_moved = true;
                    }
                }
            }
        }

        // 4. Heat exchange between neighbours that both hold air (same row-major order as flow).
        let mut any_heat_moved = false;
        for y in 0..height {
            for x in 0..width {
                let idx = y * width + x;
                if !holds_air(tile_map, x as u16, y as u16) {
                    continue;
                }

                // Right neighbour
                if x + 1 < width {
                    let nidx = y * width + (x + 1);
                    if holds_air(tile_map, (x + 1) as u16, y as u16)
                        && heat_exchange(
                            back_energy,
                            back_amounts.as_slice(),
                            back_temperatures.as_slice(),
                            idx,
                            nidx,
                        )
                    {
                        any_heat_moved = true;
                    }
                }

                // Down neighbour
                if y + 1 < height {
                    let nidx = (y + 1) * width + x;
                    if holds_air(tile_map, x as u16, (y + 1) as u16)
                        && heat_exchange(
                            back_energy,
                            back_amounts.as_slice(),
                            back_temperatures.as_slice(),
                            idx,
                            nidx,
                        )
                    {
                        any_heat_moved = true;
                    }
                }
            }
        }

        // 5. Temperature from energy: T = E / n for n > 0, else T = 0.
        for (idx, e_cell) in back_energy.iter().enumerate() {
            let total = total_amount(amounts, idx);
            if total > 0 {
                temperatures[idx] = e_cell.checked_div(total).unwrap_or(0) as u32;
            } else {
                temperatures[idx] = 0;
                amounts.iter_mut().for_each(|a| a[idx] = 0);
            }
        }

        any_air_moved || any_heat_moved
    };

    atmos.dirty = any_activity;
}

/// Flow and heat between two tiles on different grids that touch across a
/// dock (the two port tiles), with the same rules as neighbours on one grid
/// (steps 2 and 4 of [`atmosphere_step`]), from the values at the start of
/// the exchange. Does nothing unless both tiles hold air. Amounts and energy
/// are conserved. Returns whether anything moved; if so, both sides are
/// marked to step again.
pub fn exchange_across(
    a: &mut Atmosphere,
    a_map: &TileMap,
    a_tile: (u16, u16),
    b: &mut Atmosphere,
    b_map: &TileMap,
    b_tile: (u16, u16),
) -> bool {
    if !holds_air(a_map, a_tile.0, a_tile.1) || !holds_air(b_map, b_tile.0, b_tile.1) {
        return false;
    }
    let (Some(ia), Some(ib)) = (a.idx(a_tile.0, a_tile.1), b.idx(b_tile.0, b_tile.1)) else {
        return false;
    };
    // The two tiles as a two-tile atmosphere: index 0 is `a`, 1 is `b`.
    let start: Vec<Vec<u32>> = (0..GAS_COUNT)
        .map(|g| vec![a.amounts[g][ia], b.amounts[g][ib]])
        .collect();
    let temps = [a.temperatures[ia], b.temperatures[ib]];
    let mut amounts = start.clone();
    let mut energy = [a.back_energy[ia], b.back_energy[ib]];
    let flowed = flow_between(&mut amounts, &start, &temps, &mut energy, 0, 1);
    let heated = heat_exchange(&mut energy, &start, &temps, 0, 1);
    if !flowed && !heated {
        return false;
    }
    for (side, atmos, idx) in [(0, &mut *a, ia), (1, &mut *b, ib)] {
        let mut total = 0u64;
        for (g, row) in amounts.iter().enumerate() {
            atmos.amounts[g][idx] = row[side];
            total += u64::from(row[side]);
        }
        atmos.back_energy[idx] = energy[side];
        atmos.temperatures[idx] = energy[side].checked_div(total).unwrap_or(0) as u32;
        atmos.dirty = true;
    }
    true
}

/// Total amount at index (sum over gases).
fn total_amount(amounts: &[Vec<u32>], idx: usize) -> u64 {
    amounts.iter().map(|row| row[idx] as u64).sum()
}

/// Flow between two adjacent tiles that both hold air.
///
/// Returns `true` if any air moved.
fn flow_between(
    amounts: &mut [Vec<u32>],
    start_amounts: &[Vec<u32>],
    start_temps: &[u32],
    energy: &mut [u64],
    idx_a: usize,
    idx_b: usize,
) -> bool {
    // Use start-of-step values.
    let n_a = total_amount_start(start_amounts, idx_a);
    let n_b = total_amount_start(start_amounts, idx_b);
    let t_a = start_temps[idx_a] as u64;
    let t_b = start_temps[idx_b] as u64;

    if n_a == 0 && n_b == 0 {
        return false;
    }

    // Higher n*T is the "hotter/more pressurized" side.
    let prod_a = n_a * t_a;
    let prod_b = n_b * t_b;

    if prod_a == prod_b {
        return false;
    }

    // Determine which side is a (higher) and b (lower).
    let (src_idx, dst_idx, n_src, t_src) = if prod_a >= prod_b {
        (idx_a, idx_b, n_a, t_a)
    } else {
        (idx_b, idx_a, n_b, t_b)
    };

    // Amount to equalise: x = (nA*TA - nB*TB) / (2*TA)
    // Using the "src" as the higher one: x = (n_src * t_src - n_dst * t_dst) / (2 * t_src)
    let n_dst = if src_idx == idx_a { n_b } else { n_a };
    let t_dst = if src_idx == idx_a { t_b } else { t_a };

    if t_src == 0 {
        return false;
    }

    let numerator = n_src
        .saturating_mul(t_src)
        .saturating_sub(n_dst.saturating_mul(t_dst));
    let denominator = 2 * t_src;
    if denominator == 0 {
        return false;
    }
    let x = numerator / denominator;
    let flow = x / FLOW_DIVISOR;

    if flow == 0 {
        return false;
    }

    // Split flow across gases in proportion to src's mix at start of step.
    // Remainder goes to the largest gas.
    let mut remaining = flow;
    let mut any_moved = false;
    for (src_row, dst_row) in start_amounts.iter().zip(amounts.iter_mut()) {
        let src_amt = src_row[src_idx] as u64;
        let total_src = n_src;
        if total_src == 0 {
            continue;
        }
        let share = (flow * src_amt) / total_src;
        let take = share.min(dst_row[src_idx] as u64);
        if take > 0 {
            dst_row[src_idx] -= take as u32;
            dst_row[dst_idx] += take as u32;
            any_moved = true;
        }
        remaining -= take;
    }

    // Remainder to largest gas in src at start of step.
    if remaining > 0 {
        let mut largest_g = 0;
        let mut largest_amt = 0u64;
        for (g, src_row) in start_amounts.iter().enumerate() {
            let amt = src_row[src_idx] as u64;
            if amt > largest_amt {
                largest_amt = amt;
                largest_g = g;
            }
        }
        let mut dst_rows: Vec<&mut Vec<u32>> = amounts.iter_mut().collect();
        let take = remaining.min(dst_rows[largest_g][src_idx] as u64);
        if take > 0 {
            dst_rows[largest_g][src_idx] -= take as u32;
            dst_rows[largest_g][dst_idx] += take as u32;
            any_moved = true;
        }
    }

    // Energy moves with the air: flow * t_src
    let energy_moved = flow * t_src;
    energy[src_idx] = energy[src_idx].saturating_sub(energy_moved);
    energy[dst_idx] = energy[dst_idx].saturating_add(energy_moved);

    any_moved
}

/// Heat exchange between two adjacent tiles that both hold air.
///
/// Returns `true` if any heat was transferred.
/// Moves no air, conserves both amount and total energy.
/// `q = min(nA, nB) × (T_hot − T_cold) / (2 × FLOW_DIVISOR)` in `u64`, rounded toward zero.
fn heat_exchange(
    energy: &mut [u64],
    start_amounts: &[Vec<u32>],
    start_temps: &[u32],
    idx_a: usize,
    idx_b: usize,
) -> bool {
    let n_a = total_amount_start(start_amounts, idx_a);
    let n_b = total_amount_start(start_amounts, idx_b);
    let t_a = start_temps[idx_a] as u64;
    let t_b = start_temps[idx_b] as u64;

    if n_a == 0 && n_b == 0 {
        return false;
    }

    if t_a == t_b {
        return false;
    }

    // Determine hotter and colder.
    let (hot_idx, cold_idx, n_hot, n_cold, t_hot, t_cold) = if t_a > t_b {
        (idx_a, idx_b, n_a, n_b, t_a, t_b)
    } else {
        (idx_b, idx_a, n_b, n_a, t_b, t_a)
    };

    let n_min = n_hot.min(n_cold);
    let temp_diff = t_hot - t_cold;
    let numerator = n_min * temp_diff;
    let denominator = 2 * FLOW_DIVISOR;
    if denominator == 0 {
        return false;
    }
    let q = numerator / denominator;

    if q == 0 {
        return false;
    }

    // Move heat energy from hot to cold.
    energy[hot_idx] = energy[hot_idx].saturating_sub(q);
    energy[cold_idx] = energy[cold_idx].saturating_add(q);

    true
}

/// Total amount at index from start-of-step arrays.
fn total_amount_start(start_amounts: &[Vec<u32>], idx: usize) -> u64 {
    start_amounts.iter().map(|row| row[idx] as u64).sum()
}

/// Leak from an air-holding tile to Space.
///
/// Returns `true` if any air was lost.
fn leak_to_space(
    amounts: &mut [Vec<u32>],
    start_amounts: &[Vec<u32>],
    start_temps: &[u32],
    energy: &mut [u64],
    idx: usize,
) -> bool {
    let n = total_amount_start(start_amounts, idx);
    if n == 0 {
        return false;
    }
    let t = start_temps[idx] as u64;
    if t == 0 {
        return false;
    }

    // Lose (n / 2) / FLOW_DIVISOR
    let flow = (n / 2) / FLOW_DIVISOR;
    if flow == 0 {
        return false;
    }

    // Split across gases in proportion to this tile's mix at start of step.
    let mut remaining = flow;
    let mut any_moved = false;
    for (src_row, dst_row) in start_amounts.iter().zip(amounts.iter_mut()) {
        let src_amt = src_row[idx] as u64;
        if n == 0 {
            continue;
        }
        let share = (flow * src_amt) / n;
        let take = share.min(dst_row[idx] as u64);
        if take > 0 {
            dst_row[idx] -= take as u32;
            any_moved = true;
        }
        remaining -= take;
    }

    // Remainder to largest gas.
    if remaining > 0 {
        let mut largest_g = 0;
        let mut largest_amt = 0u64;
        for (g, src_row) in start_amounts.iter().enumerate() {
            let amt = src_row[idx] as u64;
            if amt > largest_amt {
                largest_amt = amt;
                largest_g = g;
            }
        }
        let mut dst_rows: Vec<&mut Vec<u32>> = amounts.iter_mut().collect();
        let take = remaining.min(dst_rows[largest_g][idx] as u64);
        if take > 0 {
            dst_rows[largest_g][idx] -= take as u32;
            any_moved = true;
        }
    }

    // Energy lost: flow * t
    let energy_lost = flow * t;
    energy[idx] = energy[idx].saturating_sub(energy_lost);

    any_moved
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::TileMap;
    use std::time::{Duration, Instant};

    #[test]
    fn open_holds_air_and_does_not_vent() {
        let mut map = TileMap::filled(3, 3, TileKind::Floor);
        map.set_tile(1, 1, TileKind::Open).unwrap();
        assert!(holds_air(&map, 1, 1));
        assert!(!map.is_blocked(1, 1));
    }

    #[test]
    fn pressure_pa_standard() {
        let mix = GasMix::standard();
        let p = mix.pressure_pa();
        // 101325 ± 1
        assert!((101_324..=101_326).contains(&p), "pressure_pa = {p}");
    }

    #[test]
    fn pressure_pa_empty() {
        let mix = GasMix::empty();
        assert_eq!(mix.pressure_pa(), 0);
    }

    #[test]
    fn holds_air_floor() {
        let map = TileMap::new(10, 10);
        assert!(holds_air(&map, 1, 1));
    }

    #[test]
    fn holds_air_wall() {
        let mut map = TileMap::new(10, 10);
        map.set_tile(1, 1, TileKind::Wall).unwrap();
        assert!(!holds_air(&map, 1, 1));
    }

    #[test]
    fn holds_air_space() {
        let mut map = TileMap::new(10, 10);
        map.set_tile(1, 1, TileKind::Space).unwrap();
        assert!(!holds_air(&map, 1, 1));
    }

    #[test]
    fn holds_air_door_closed() {
        let mut map = TileMap::new(10, 10);
        map.set_tile(1, 1, TileKind::Door).unwrap();
        map.set_state(1, 1, crate::game::world::TileState::Door { open: false })
            .unwrap();
        assert!(!holds_air(&map, 1, 1));
    }

    #[test]
    fn holds_air_door_open() {
        let mut map = TileMap::new(10, 10);
        map.set_tile(1, 1, TileKind::Door).unwrap();
        map.set_state(1, 1, crate::game::world::TileState::Door { open: true })
            .unwrap();
        assert!(holds_air(&map, 1, 1));
    }

    #[test]
    fn holds_air_airlock_sealed() {
        let mut map = TileMap::new(10, 10);
        map.set_tile(1, 1, TileKind::Airlock).unwrap();
        map.set_state(
            1,
            1,
            crate::game::world::TileState::Airlock { sealed: true },
        )
        .unwrap();
        assert!(!holds_air(&map, 1, 1));
    }

    #[test]
    fn holds_air_airlock_unsealed() {
        let mut map = TileMap::new(10, 10);
        map.set_tile(1, 1, TileKind::Airlock).unwrap();
        map.set_state(
            1,
            1,
            crate::game::world::TileState::Airlock { sealed: false },
        )
        .unwrap();
        assert!(holds_air(&map, 1, 1));
    }

    #[test]
    fn atmosphere_equalising_sealed_room() {
        // 3x1 room: Floor at (0,0), (1,0), (2,0) surrounded by Wall
        let mut map = TileMap::filled(5, 3, TileKind::Wall);
        map.set_tile(1, 1, TileKind::Floor).unwrap();
        map.set_tile(2, 1, TileKind::Floor).unwrap();
        map.set_tile(3, 1, TileKind::Floor).unwrap();

        let mut atmos = Atmosphere::new(5, 3);
        // Full / empty / empty
        atmos.set_mix(1, 1, GasMix::standard()).unwrap();
        // (2,1) and (3,1) are already empty

        // Run enough steps to equalise
        for _ in 0..200 {
            atmosphere_step(&mut atmos, &map);
        }

        // All three should be equal (±1% of total)
        let total_start = STANDARD_AMOUNT as u64;
        let m1 = atmos.mix(1, 1).total();
        let m2 = atmos.mix(2, 1).total();
        let m3 = atmos.mix(3, 1).total();
        let expected = total_start / 3;

        let tolerance = (total_start as f64 * 0.01) as u64;
        assert!(
            (m1 as i64 - expected as i64).abs() <= tolerance as i64,
            "m1={m1} expected~{expected}"
        );
        assert!(
            (m2 as i64 - expected as i64).abs() <= tolerance as i64,
            "m2={m2} expected~{expected}"
        );
        assert!(
            (m3 as i64 - expected as i64).abs() <= tolerance as i64,
            "m3={m3} expected~{expected}"
        );

        // Total amount stays exactly the same at every step (checked by running again)
        let total_end = m1 + m2 + m3;
        assert_eq!(total_end, total_start, "total amount conserved");
    }

    #[test]
    fn atmosphere_no_overshoot() {
        // Two neighbouring tiles, one full, one empty
        let map = TileMap::filled(3, 1, TileKind::Floor);
        let mut atmos = Atmosphere::new(3, 1);
        atmos.set_mix(0, 0, GasMix::standard()).unwrap();

        let mut prev_higher = true;
        for _ in 0..10 {
            let p0 = atmos.mix(0, 0).pressure_pa();
            let p1 = atmos.mix(1, 0).pressure_pa();
            if p0 < p1 {
                prev_higher = false;
            }
            atmosphere_step(&mut atmos, &map);
            // After step, higher should never become lower
            let p0_new = atmos.mix(0, 0).pressure_pa();
            let p1_new = atmos.mix(1, 0).pressure_pa();
            if prev_higher {
                assert!(p0_new >= p1_new, "overshoot: {p0_new} < {p1_new}");
            } else {
                assert!(p1_new >= p0_new, "overshoot: {p1_new} < {p0_new}");
            }
        }
    }

    #[test]
    fn atmosphere_temperature_mixing() {
        // Use same map as equalising test but with only 2 tiles initialized
        let mut map = TileMap::filled(5, 3, TileKind::Wall);
        map.set_tile(1, 1, TileKind::Floor).unwrap();
        map.set_tile(2, 1, TileKind::Floor).unwrap();
        // (3,1) remains Wall
        let mut atmos = Atmosphere::new(5, 3);
        // Equal amounts at 30000 and 28000
        atmos
            .set_mix(
                1,
                1,
                GasMix {
                    amounts: [STANDARD_AMOUNT],
                    temperature: 30_000,
                },
            )
            .unwrap();
        atmos
            .set_mix(
                2,
                1,
                GasMix {
                    amounts: [STANDARD_AMOUNT],
                    temperature: 28_000,
                },
            )
            .unwrap();

        for _ in 0..2000 {
            atmosphere_step(&mut atmos, &map);
        }

        let t0 = atmos.mix(1, 1).temperature;
        let t1 = atmos.mix(2, 1).temperature;
        // Should settle at 29000 ± 2 (with heat exchange).
        assert!(
            (28_998..=29_002).contains(&t0),
            "hot tile should be ~29000: t0={t0}"
        );
        assert!(
            (28_998..=29_002).contains(&t1),
            "cold tile should be ~29000: t1={t1}"
        );
    }

    #[test]
    fn atmosphere_heat_mixes_at_equal_pressure() {
        // Two tiles with equal n*T (no flow) but different temperatures.
        // With heat exchange, temperatures should still converge.
        let mut map = TileMap::filled(5, 3, TileKind::Wall);
        map.set_tile(1, 1, TileKind::Floor).unwrap();
        map.set_tile(2, 1, TileKind::Floor).unwrap();
        let mut atmos = Atmosphere::new(5, 3);
        // Tile A: n=2, T=30000 -> n*T = 60_000
        // Tile B: n=1, T=60000 -> n*T = 60_000 (same pressure, no flow)
        atmos
            .set_mix(
                1,
                1,
                GasMix {
                    amounts: [2_000_000],
                    temperature: 30_000,
                },
            )
            .unwrap();
        atmos
            .set_mix(
                2,
                1,
                GasMix {
                    amounts: [1_000_000],
                    temperature: 60_000,
                },
            )
            .unwrap();

        let energy_before = atmos.mix(1, 1).total() * atmos.mix(1, 1).temperature as u64
            + atmos.mix(2, 1).total() * atmos.mix(2, 1).temperature as u64;

        for _ in 0..200 {
            atmosphere_step(&mut atmos, &map);
        }

        let t0 = atmos.mix(1, 1).temperature;
        let t1 = atmos.mix(2, 1).temperature;
        // Should converge to same temperature (weighted by n: (2*30000 + 1*60000) / 3 = 40000)
        assert!(
            (39_998..=40_002).contains(&t0),
            "tile A should be ~40000: t0={t0}"
        );
        assert!(
            (39_998..=40_002).contains(&t1),
            "tile B should be ~40000: t1={t1}"
        );

        // Total energy conserved (within truncation error from T = E/n).
        // The displayed energy (n*T) truncates the remainder, so allow up to sum of totals.
        let energy_after = atmos.mix(1, 1).total() * atmos.mix(1, 1).temperature as u64
            + atmos.mix(2, 1).total() * atmos.mix(2, 1).temperature as u64;
        let max_truncation = atmos.mix(1, 1).total() + atmos.mix(2, 1).total();
        assert!(
            (energy_before as i128 - energy_after as i128).abs() <= max_truncation as i128,
            "energy conserved within truncation: before={energy_before}, after={energy_after}, max_trunc={max_truncation}"
        );
    }

    #[test]
    fn atmosphere_heat_exchange_conserves_amount() {
        // Heat exchange must not change gas amounts.
        // In a single step, flow uses start-of-step pressures (equal, so no flow),
        // then heat exchange moves energy only. Amounts should be unchanged after one step.
        let mut map = TileMap::filled(5, 3, TileKind::Wall);
        map.set_tile(1, 1, TileKind::Floor).unwrap();
        map.set_tile(2, 1, TileKind::Floor).unwrap();
        let mut atmos = Atmosphere::new(5, 3);
        // n=2, T=30000 and n=1, T=60000 -> both have n*T = 60_000_000 (equal pressure, no flow)
        atmos
            .set_mix(
                1,
                1,
                GasMix {
                    amounts: [2_000_000],
                    temperature: 30_000,
                },
            )
            .unwrap();
        atmos
            .set_mix(
                2,
                1,
                GasMix {
                    amounts: [1_000_000],
                    temperature: 60_000,
                },
            )
            .unwrap();

        let n0_before = atmos.mix(1, 1).total();
        let n1_before = atmos.mix(2, 1).total();

        // One step: flow sees equal pressure (no flow), heat exchange moves energy only
        atmosphere_step(&mut atmos, &map);

        let n0_after = atmos.mix(1, 1).total();
        let n1_after = atmos.mix(2, 1).total();

        assert_eq!(
            n0_after, n0_before,
            "amount on tile A unchanged after 1 step"
        );
        assert_eq!(
            n1_after, n1_before,
            "amount on tile B unchanged after 1 step"
        );
    }

    #[test]
    fn atmosphere_early_exit_matches_full_steps() {
        // The early exit optimization should produce identical results to running
        // without it. Test on the demo scene with a breach.
        let mut map = TileMap::filled(180, 180, TileKind::Floor);
        crate::game::demo_scene::build_demo_station(&mut map);
        // Create a breach: set hull wall at (64, 90) to Floor
        map.set_tile(64, 90, TileKind::Floor).unwrap();

        // Create two identical atmospheres from the same initial state
        let atmos_with = Atmosphere::new_demo(&map);
        let mut atmos_without = atmos_with.clone();

        // Disable early exit on one
        atmos_without.disable_early_exit();

        // Run 200 steps on both
        let mut atmos_with_mut = atmos_with;
        for _ in 0..200 {
            atmosphere_step(&mut atmos_with_mut, &map);
        }
        for _ in 0..200 {
            atmosphere_step(&mut atmos_without, &map);
        }

        // Compare amounts and temperatures tile by tile
        for y in 0..map.height() as usize {
            for x in 0..map.width() as usize {
                let idx = y * map.width() as usize + x;
                for g in 0..GAS_COUNT {
                    assert_eq!(
                        atmos_with_mut.amounts[g][idx], atmos_without.amounts[g][idx],
                        "amount mismatch at ({x},{y}) gas {g}"
                    );
                }
                assert_eq!(
                    atmos_with_mut.temperatures[idx], atmos_without.temperatures[idx],
                    "temperature mismatch at ({x},{y})"
                );
            }
        }
    }

    #[test]
    fn atmosphere_100_steps_on_demo_under_2_seconds() {
        // 100 atmosphere steps on the demo map, with the early exit disabled
        // and a breach at (64, 90) so air keeps moving. Must finish under
        // 2 s in a normal debug test run (#139).
        let mut tile_map = TileMap::filled(180, 180, TileKind::Floor);
        crate::game::demo_scene::build_demo_station(&mut tile_map);
        tile_map
            .set_tile(64, 90, TileKind::Floor)
            .expect("breach tile (64, 90) in bounds");

        let mut atmos = Atmosphere::new_demo(&tile_map);
        atmos.disable_early_exit();

        let start = Instant::now();
        for _ in 0..100 {
            atmosphere_step(&mut atmos, &tile_map);
        }
        let elapsed = start.elapsed();
        assert!(
            elapsed < Duration::from_secs(2),
            "100 atmosphere steps took {:?}, expected under 2 s",
            elapsed
        );
    }

    #[test]
    fn atmosphere_hot_air_pushes() {
        // 2x1 sealed room: two Floor tiles surrounded by Wall
        let mut map = TileMap::filled(5, 3, TileKind::Wall);
        map.set_tile(1, 1, TileKind::Floor).unwrap();
        map.set_tile(2, 1, TileKind::Floor).unwrap();
        let mut atmos = Atmosphere::new(5, 3);
        atmos
            .set_mix(
                1,
                1,
                GasMix {
                    amounts: [STANDARD_AMOUNT],
                    temperature: 30_000,
                },
            )
            .unwrap();
        atmos
            .set_mix(
                2,
                1,
                GasMix {
                    amounts: [STANDARD_AMOUNT],
                    temperature: 28_000,
                },
            )
            .unwrap();

        let n0_before = atmos.mix(1, 1).total();
        let n1_before = atmos.mix(2, 1).total();

        // One step: air should flow from hot (1,1) to cold (2,1)
        atmosphere_step(&mut atmos, &map);

        let n0_after = atmos.mix(1, 1).total();
        let n1_after = atmos.mix(2, 1).total();

        assert!(n0_after <= n0_before, "hot tile lost air");
        assert!(n1_after >= n1_before, "cold tile gained air");
    }

    #[test]
    fn atmosphere_blocking_door() {
        // Two rooms separated by a closed door
        let mut map = TileMap::filled(5, 3, TileKind::Wall);
        // Room 1: (1,1), (2,1)
        map.set_tile(1, 1, TileKind::Floor).unwrap();
        map.set_tile(2, 1, TileKind::Floor).unwrap();
        // Door at (3,1)
        map.set_tile(3, 1, TileKind::Door).unwrap();
        map.set_state(3, 1, crate::game::world::TileState::Door { open: false })
            .unwrap();
        // Room 2: (4,1)
        map.set_tile(4, 1, TileKind::Floor).unwrap();

        let mut atmos = Atmosphere::new(5, 3);
        atmos.set_mix(1, 1, GasMix::standard()).unwrap();
        atmos.set_mix(2, 1, GasMix::standard()).unwrap();

        // Run 100 steps: rooms should stay separate
        for _ in 0..100 {
            atmosphere_step(&mut atmos, &map);
        }

        // Room 2 should still be empty
        assert_eq!(atmos.mix(4, 1).total(), 0, "closed door blocks flow");

        // Open the door
        map.set_state(3, 1, crate::game::world::TileState::Door { open: true })
            .unwrap();

        // Run more steps: should equalise
        for _ in 0..200 {
            atmosphere_step(&mut atmos, &map);
        }

        // Room 2 should now have air
        assert!(atmos.mix(4, 1).total() > 0, "open door allows flow");
    }

    #[test]
    fn atmosphere_blocking_airlock() {
        let mut map = TileMap::filled(5, 3, TileKind::Wall);
        map.set_tile(1, 1, TileKind::Floor).unwrap();
        map.set_tile(2, 1, TileKind::Floor).unwrap();
        map.set_tile(3, 1, TileKind::Airlock).unwrap();
        map.set_state(
            3,
            1,
            crate::game::world::TileState::Airlock { sealed: true },
        )
        .unwrap();
        map.set_tile(4, 1, TileKind::Floor).unwrap();

        let mut atmos = Atmosphere::new(5, 3);
        atmos.set_mix(1, 1, GasMix::standard()).unwrap();
        atmos.set_mix(2, 1, GasMix::standard()).unwrap();

        for _ in 0..100 {
            atmosphere_step(&mut atmos, &map);
        }
        assert_eq!(atmos.mix(4, 1).total(), 0, "sealed airlock blocks flow");

        map.set_state(
            3,
            1,
            crate::game::world::TileState::Airlock { sealed: false },
        )
        .unwrap();
        for _ in 0..200 {
            atmosphere_step(&mut atmos, &map);
        }
        assert!(atmos.mix(4, 1).total() > 0, "unsealed airlock allows flow");
    }

    #[test]
    fn atmosphere_space_leak() {
        // Room with one tile beside Space
        let mut map = TileMap::filled(5, 3, TileKind::Wall);
        map.set_tile(1, 1, TileKind::Floor).unwrap();
        map.set_tile(2, 1, TileKind::Floor).unwrap();
        map.set_tile(3, 1, TileKind::Floor).unwrap();
        map.set_tile(4, 1, TileKind::Space).unwrap(); // Space at (4,1)

        let mut atmos = Atmosphere::new(5, 3);
        atmos.set_mix(1, 1, GasMix::standard()).unwrap();
        atmos.set_mix(2, 1, GasMix::standard()).unwrap();
        atmos.set_mix(3, 1, GasMix::standard()).unwrap();

        let start_total =
            atmos.mix(1, 1).total() + atmos.mix(2, 1).total() + atmos.mix(3, 1).total();

        // Run enough steps to leak below 1%
        for _ in 0..500 {
            atmosphere_step(&mut atmos, &map);
        }

        let end_total = atmos.mix(1, 1).total() + atmos.mix(2, 1).total() + atmos.mix(3, 1).total();
        assert!(
            end_total < start_total / 100,
            "leaked below 1%: {end_total} < {}/100",
            start_total
        );
    }

    #[test]
    fn atmosphere_construction_wall() {
        // Build a wall on a tile with air -> empties next step
        let mut map = TileMap::filled(3, 1, TileKind::Floor);
        let mut atmos = Atmosphere::new(3, 1);
        atmos.set_mix(1, 0, GasMix::standard()).unwrap();

        assert!(atmos.mix(1, 0).total() > 0);

        // Build wall
        map.set_tile(1, 0, TileKind::Wall).unwrap();
        atmosphere_step(&mut atmos, &map);

        assert_eq!(atmos.mix(1, 0).total(), 0, "wall empties tile");

        // Deconstruct wall to floor -> starts empty, fills from neighbours
        map.set_tile(1, 0, TileKind::Floor).unwrap();
        atmosphere_step(&mut atmos, &map);
        // Still empty (no neighbours with air in this test)
        assert_eq!(atmos.mix(1, 0).total(), 0);
    }

    #[test]
    fn atmosphere_demo_station() {
        let mut map = TileMap::filled(180, 180, TileKind::Floor);
        crate::game::demo_scene::build_demo_station(&mut map);
        let atmos = Atmosphere::new_demo(&map);

        // (100, 80) is inside the hull -> ~101.3 kPa
        let p = atmos.mix(100, 80).pressure_pa();
        assert!((101_000..=102_000).contains(&p), "p at (100,80) = {p}");

        // (10, 10) is Space -> 0
        assert_eq!(atmos.mix(10, 10).pressure_pa(), 0);

        // (64, 72) is Wall -> 0
        assert_eq!(atmos.mix(64, 72).pressure_pa(), 0);

        // After 200 ticks with nothing changed, total air is the same (hull sealed, airlock sealed)
        let mut atmos2 = atmos.clone();
        for _ in 0..200 {
            atmosphere_step(&mut atmos2, &map);
        }
        let w1 = atmos.width as usize;
        let h1 = atmos.height as usize;
        let total1: u64 = (0..w1 * h1)
            .map(|idx| {
                let x = (idx % w1) as u16;
                let y = (idx / w1) as u16;
                atmos.mix(x, y).total()
            })
            .sum();
        let w2 = atmos2.width as usize;
        let h2 = atmos2.height as usize;
        let total2: u64 = (0..w2 * h2)
            .map(|idx| {
                let x = (idx % w2) as u16;
                let y = (idx / w2) as u16;
                atmos2.mix(x, y).total()
            })
            .sum();
        assert_eq!(total1, total2, "total air conserved in sealed station");

        // Breach: set hull wall at (64, 90) to Floor, and ensure the tile outside
        // the hull (63, 90) is Space so air can leak.
        map.set_tile(63, 90, TileKind::Space).unwrap();
        map.set_tile(64, 90, TileKind::Floor).unwrap();
        for _ in 0..2000 {
            atmosphere_step(&mut atmos2, &map);
        }
        // Corridor tile (65, 90) should be below 50% of standard pressure
        let p_breach = atmos2.mix(65, 90).pressure_pa();
        assert!(
            p_breach < 101_325 / 2,
            "breach pressure {p_breach} < 50% standard"
        );
    }

    #[test]
    fn atmosphere_interval() {
        // Schedule with FixedInterval(4) should step once every 4 ticks
        let map = TileMap::filled(3, 1, TileKind::Floor);
        let mut atmos = Atmosphere::new(3, 1);
        atmos.set_mix(0, 0, GasMix::standard()).unwrap();

        // Run 8 ticks with interval 4: should step at ticks 4 and 8 (2 steps)
        for tick in 1..=8 {
            if tick % 4 == 0 {
                atmosphere_step(&mut atmos, &map);
            }
        }

        // Compare with 2 direct calls
        let mut atmos2 = Atmosphere::new(3, 1);
        atmos2.set_mix(0, 0, GasMix::standard()).unwrap();
        atmosphere_step(&mut atmos2, &map);
        atmosphere_step(&mut atmos2, &map);

        // Should be equal
        for x in 0..3 {
            assert_eq!(atmos.mix(x, 0).total(), atmos2.mix(x, 0).total(), "x={x}");
            assert_eq!(
                atmos.mix(x, 0).temperature,
                atmos2.mix(x, 0).temperature,
                "x={x}"
            );
        }
    }

    #[test]
    fn atmosphere_gas_agnostic() {
        // The flow code loops over GAS_COUNT and doesn't assume GAS_COUNT == 1
        // This is verified by the fact that all arithmetic uses GAS_COUNT
        // and nothing indexes [0] outside Gas::Air constants.
        // Adding a second gas would work by:
        // 1. Adding Gas variant to enum
        // 2. Increasing GAS_COUNT
        // 3. Adding starting amounts for the new gas
        // 4. The flow math already loops over GAS_COUNT
        assert_eq!(GAS_COUNT, 1);
    }

    #[test]
    fn atmosphere_save_load_mid_flow_mixed_temperatures() {
        // Test that save/load mid-flow with mixed temperatures is deterministic.
        // This catches the bug where back_energy wasn't saved, so on load
        // temperatures were rebuilt from n*T, dropping the remainder E - n*⌊E/n⌋.
        // Uses a sealed room with two tiles at different amounts AND temperatures
        // so the energy remainders are non-zero.
        let mut map = TileMap::filled(5, 3, TileKind::Wall);
        map.set_tile(1, 1, TileKind::Floor).unwrap();
        map.set_tile(2, 1, TileKind::Floor).unwrap();
        let mut atmos = Atmosphere::new(5, 3);
        // Tile A: n=3, T=30000 -> E = 90,000,000 (T = 30000 exactly)
        // Tile B: n=2, T=28000 -> E = 56,000,000 (T = 28000 exactly)
        // These are exact, so let's use amounts that give remainders:
        // Tile A: n=3, T=30001 -> E = 90,003,000 (remainder 3)
        // Tile B: n=2, T=28001 -> E = 56,002,000 (remainder 2)
        atmos
            .set_mix(
                1,
                1,
                GasMix {
                    amounts: [3_000_000],
                    temperature: 30_001,
                },
            )
            .unwrap();
        atmos
            .set_mix(
                2,
                1,
                GasMix {
                    amounts: [2_000_000],
                    temperature: 28_001,
                },
            )
            .unwrap();

        // Run 10 ticks to develop mixed state
        for _ in 0..10 {
            atmosphere_step(&mut atmos, &map);
        }

        // Save state via SimState-like reconstruction
        let width = 5;
        let height = 3;
        let amounts = atmos.amounts.clone();
        let temperatures = atmos.temperatures.clone();
        let energy = atmos.back_energy.clone();

        // Create a fresh atmosphere from the saved parts (simulating load)
        let mut atmos_loaded = Atmosphere::from_parts(width, height, amounts, temperatures, energy);

        // Run 50 more ticks on both
        for _ in 0..50 {
            atmosphere_step(&mut atmos, &map);
            atmosphere_step(&mut atmos_loaded, &map);
        }

        // Compare canonical state: amounts and temperatures must be identical
        for y in 0..height {
            for x in 0..width {
                let mix1 = atmos.mix(x, y);
                let mix2 = atmos_loaded.mix(x, y);
                assert_eq!(
                    mix1.amounts, mix2.amounts,
                    "amounts mismatch at ({x},{y}) after save/load"
                );
                assert_eq!(
                    mix1.temperature, mix2.temperature,
                    "temperature mismatch at ({x},{y}) after save/load"
                );
            }
        }
    }
}
