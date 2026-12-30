//! The gases mixing, each on its own: a slower pass than the pressure step
//! ([`super::atmosphere_step`]), every [`MIX_INTERVAL`] ticks.
//!
//! Between two neighbouring tiles that both hold air, each gas moves from
//! where there is more of it toward where there is less: `(a − b) / (2 ×
//! MIX_DIVISOR)` of it, `a` and `b` its amounts at the start of the pass,
//! rounded toward zero, with its energy at its source's temperature. So
//! carbon dioxide breathed out at even pressure spreads, a scrubber draws
//! it in from round about, and what life support adds or takes evens out
//! without waking the pressure step. Beside what fills part of a tile, by
//! the room there is and through the open part of the side between
//! (`super::shaped`). All integer maths; no gas or energy
//! is made or lost.
//!
//! A pass looks only where the gases may be uneven ([`MixMarks`]):
//! the tiles changed since the last pass and those it moved gas on, and
//! their neighbours. Everywhere else no pair of neighbours differs enough to
//! move anything, so the pass gives exactly what a pass over the whole
//! level would. With nothing changed and nothing moved, it is skipped.

use super::shaped::Joint;
use super::step::{move_energy, move_gas};
use super::{holds_air, Atmosphere};
use crate::game::world::TileMap;

mod marks;
pub(super) use marks::MixMarks;

/// Ticks between mixing passes.
pub const MIX_INTERVAL: u64 = 5;

/// Each pass moves `1 / (2 × MIX_DIVISOR)` of a gas's difference between
/// neighbours. At 4, a tile gives at most half of what it has more than
/// its four neighbours, so the pass never overshoots.
const MIX_DIVISOR: i64 = 4;

/// The least difference between neighbours that moves any gas.
const MIX_LEAST: u32 = 2 * MIX_DIVISOR as u32;

/// One mixing pass over `atmos`, neighbours in row-major order (right,
/// then down), from the amounts at its start. Returns whether any gas
/// moved.
pub fn mix_step(atmos: &mut Atmosphere, tile_map: &TileMap) -> bool {
    if atmos.mix_gen != tile_map.air_generation() {
        atmos.mix_everywhere();
    }
    if !atmos.mix_marks.any() {
        return false;
    }
    atmos.mix_gen = tile_map.air_generation();
    let width = usize::from(atmos.width);
    // New walls since the last step: that step must still clear them.
    atmos.stray_air |= atmos.air.refresh(tile_map);
    atmos.snapshot(atmos.air.span());
    let Atmosphere {
        amounts,
        temperatures,
        back_amounts,
        back_temperatures,
        back_energy,
        air,
        mix_marks,
        ..
    } = &mut *atmos;
    // The pairs to look at, found once for all the gases.
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    let mut shaped: Vec<(usize, usize, Joint)> = Vec::new();
    for tile in &air.tiles {
        if mix_marks.at(tile.idx) {
            let [right, down] = air.joints(tile);
            for (joined, beside, joint) in [
                (tile.right, tile.idx + 1, right),
                (tile.down, tile.idx + width, down),
            ] {
                match joined {
                    true if joint == Joint::PLAIN => pairs.push((tile.idx, beside)),
                    true => shaped.push((tile.idx, beside, joint)),
                    false => {}
                }
            }
        }
    }
    // The tiles whose gas moved, once each, for their temperatures after.
    let mut touched: Vec<usize> = Vec::new();
    let mut seen = vec![false; temperatures.len()];
    for (row, start) in amounts.iter_mut().zip(back_amounts.iter()) {
        let (row, start) = (row.as_mut_slice(), start.as_slice());
        let mut moved = |(a, b): (usize, usize)| {
            for moved in [a, b] {
                if !seen[moved] {
                    seen[moved] = true;
                    touched.push(moved);
                }
            }
        };
        for &(a, b) in &pairs {
            // Most pairs are even, or as good as: past those quickly.
            if start[a].abs_diff(start[b]) < MIX_LEAST {
                continue;
            }
            let much = mixing(start, (a, b));
            if mix_gas(row, much, back_temperatures, back_energy, (a, b)) {
                moved((a, b));
            }
        }
        for &(a, b, joint) in &shaped {
            let much = mixing_by_room(start, (a, b), joint);
            if mix_gas(row, much, back_temperatures, back_energy, (a, b)) {
                moved((a, b));
            }
        }
    }
    mix_marks.clear();
    for &idx in &touched {
        let total: u64 = amounts.iter().map(|row| u64::from(row[idx])).sum();
        temperatures[idx] = back_energy[idx].checked_div(total).unwrap_or(0) as u32;
    }
    for &idx in &touched {
        atmos.mix_at(idx);
    }
    !touched.is_empty()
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
        atmos.mix_at(idx);
    }
    super::heat::share_unsettled(a, b);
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
        moved |= mix_gas(row, mixing(start_row, (a, b)), start_temps, energy, (a, b));
    }
    moved
}

/// How much of a gas goes from tile `a` to `b` (back, below 0), from its
/// start amounts.
fn mixing(start: &[u32], (a, b): (usize, usize)) -> i64 {
    (i64::from(start[a]) - i64::from(start[b])) / (2 * MIX_DIVISOR)
}

/// [`mixing`] between tiles joined as `joint` tells: toward as much of it for
/// the room in each.
fn mixing_by_room(start: &[u32], (a, b): (usize, usize), joint: Joint) -> i64 {
    let [ra, rb] = joint.rooms.map(|room| room as i64);
    let apart = i64::from(start[a]) * rb - i64::from(start[b]) * ra;
    let much = apart / ((ra + rb) * MIX_DIVISOR);
    much.signum() * joint.through(much.unsigned_abs()) as i64
}

/// `d` of one gas moving from tile `a` to `b`, or back when it is below 0.
/// Returns whether any did.
fn mix_gas(
    row: &mut [u32],
    d: i64,
    start_temps: &[u32],
    energy: &mut [u64],
    (a, b): (usize, usize),
) -> bool {
    if d == 0 {
        return false;
    }
    let (from, to) = if d > 0 { (a, b) } else { (b, a) };
    let took = move_gas(row, from, to, d.unsigned_abs());
    move_energy(energy, from, to, took * u64::from(start_temps[from]));
    took > 0
}

#[cfg(test)]
mod tests;
