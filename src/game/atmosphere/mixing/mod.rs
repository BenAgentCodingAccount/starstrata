//! The gases mixing, each on its own: a slower pass than the pressure step
//! ([`super::atmosphere_step`]), every [`MIX_INTERVAL`] ticks.
//!
//! Between two neighbouring tiles that both hold air, each gas moves from
//! where there is more of it toward where there is less: `(a − b) / (2 ×
//! MIX_DIVISOR)` of it, `a` and `b` its amounts at the start of the pass,
//! rounded toward zero, with its energy at its source's temperature. So
//! carbon dioxide breathed out at even pressure spreads, a scrubber draws
//! it in from round about, and what life support adds or takes evens out
//! without waking the pressure step. All integer maths; no gas or energy
//! is made or lost.
//!
//! A pass is skipped while nothing has changed the air since the last one
//! moved nothing ([`super::Atmosphere`]'s `mixing`), which it would do
//! again.

use super::step::{move_energy, move_gas};
use super::{holds_air, Atmosphere};
use crate::game::world::TileMap;

/// Ticks between mixing passes.
pub const MIX_INTERVAL: u64 = 10;

/// Each pass moves `1 / (2 × MIX_DIVISOR)` of a gas's difference between
/// neighbours. At 4, a tile gives at most half of what it has more than
/// its four neighbours, so the pass never overshoots.
const MIX_DIVISOR: i64 = 4;

/// One mixing pass over `atmos`, neighbours in row-major order (right,
/// then down), from the amounts at its start. Returns whether any gas
/// moved.
pub fn mix_step(atmos: &mut Atmosphere, tile_map: &TileMap) -> bool {
    if !atmos.mixing && atmos.mix_gen == tile_map.generation() {
        return false;
    }
    atmos.mix_gen = tile_map.generation();
    let width = usize::from(atmos.width);
    let height = usize::from(atmos.height);
    if atmos.air_mask_gen != Some(tile_map.generation()) {
        atmos.air_mask = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .map(|(x, y)| holds_air(tile_map, x as u16, y as u16))
            .collect();
        atmos.air_mask_gen = Some(tile_map.generation());
    }
    for (back, now) in atmos.back_amounts.iter_mut().zip(&atmos.amounts) {
        back.copy_from_slice(now);
    }
    atmos.back_temperatures.copy_from_slice(&atmos.temperatures);
    let Atmosphere {
        amounts,
        temperatures,
        back_amounts,
        back_temperatures,
        back_energy,
        air_mask: air,
        ..
    } = &mut *atmos;
    // The tiles whose gas moved, for their temperatures after.
    let mut touched: Vec<usize> = Vec::new();
    for y in 0..height {
        let row = y * width;
        for x in 0..width {
            let idx = row + x;
            if !air[idx] {
                continue;
            }
            if x + 1 < width && air[idx + 1] {
                let b = idx + 1;
                if mix_pair(
                    amounts,
                    back_amounts,
                    back_temperatures,
                    back_energy,
                    idx,
                    b,
                ) {
                    touched.push(idx);
                    touched.push(b);
                }
            }
            if y + 1 < height && air[idx + width] {
                let b = idx + width;
                if mix_pair(
                    amounts,
                    back_amounts,
                    back_temperatures,
                    back_energy,
                    idx,
                    b,
                ) {
                    touched.push(idx);
                    touched.push(b);
                }
            }
        }
    }
    for &idx in &touched {
        let total: u64 = amounts.iter().map(|row| u64::from(row[idx])).sum();
        temperatures[idx] = back_energy[idx].checked_div(total).unwrap_or(0) as u32;
    }
    let moved = !touched.is_empty();
    atmos.mixing = moved;
    moved
}

/// The gases mixing between two tiles on different levels or grids that
/// touch (an opening between levels, a dock's ports), by the same rule.
/// Does nothing unless both hold air. Returns whether any gas moved; if
/// so, both mix again next pass.
pub fn mix_across(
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
    let start: Vec<Vec<u32>> = a
        .amounts
        .iter()
        .zip(&b.amounts)
        .map(|(ra, rb)| vec![ra[ia], rb[ib]])
        .collect();
    let temps = [a.temperatures[ia], b.temperatures[ib]];
    let mut amounts = start.clone();
    let mut energy = [a.back_energy[ia], b.back_energy[ib]];
    if !mix_pair(&mut amounts, &start, &temps, &mut energy, 0, 1) {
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
        atmos.mixing = true;
    }
    true
}

/// Each gas moving between tiles `a` and `b`, from the start amounts.
/// Returns whether any moved.
fn mix_pair(
    amounts: &mut [Vec<u32>],
    start: &[Vec<u32>],
    start_temps: &[u32],
    energy: &mut [u64],
    a: usize,
    b: usize,
) -> bool {
    let mut moved = false;
    for (row, start_row) in amounts.iter_mut().zip(start) {
        let d = (i64::from(start_row[a]) - i64::from(start_row[b])) / (2 * MIX_DIVISOR);
        if d == 0 {
            continue;
        }
        let (from, to) = if d > 0 { (a, b) } else { (b, a) };
        let took = move_gas(row, from, to, d.unsigned_abs());
        move_energy(energy, from, to, took * u64::from(start_temps[from]));
        moved |= took > 0;
    }
    moved
}

#[cfg(test)]
mod tests;
