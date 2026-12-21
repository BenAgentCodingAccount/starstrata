//! One atmosphere step: air flow, leaks to space and heat between tiles,
//! all in integer maths that makes and loses no gas or energy.

use super::heat::share_unsettled;
use super::*;

/// One atmosphere step: equalise between neighbours, leak to space, move temperature with air, and exchange heat.
///
/// All integer maths. Runs in place using back buffers.
///
/// 1. Tiles that don't hold air are set to empty first (newly built wall, closed door, new Space).
///    A wall or a closed door pushes its air and energy out to its neighbours that hold air,
///    shared evenly (remainders to the first, in the order left, right, up, down); only
///    with no such neighbour is it lost. Air on a tile that became Space is gone.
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
/// 7. Nothing else in the step changes temperature (no conduction, no expansion cooling);
///    fires warm tiles and the hull cools them outside it (`heat.rs`).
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

        // 1. Tiles that don't hold air are set to empty first, a wall's or
        // a closed door's air pushed out to its neighbours.
        // Also zero their energy.
        let mut displaced = false;
        for y in 0..height {
            for x in 0..width {
                if !holds_air(tile_map, x as u16, y as u16) {
                    let idx = y * width + x;
                    if tile_map.tile(x as u16, y as u16) != Some(TileKind::Space)
                        && total_amount(amounts, idx) > 0
                    {
                        let to = air_neighbours(tile_map, x, y, width, height);
                        displaced |= displace(amounts, back_energy, idx, &to);
                    }
                    amounts.iter_mut().for_each(|a| a[idx] = 0);
                    temperatures[idx] = 0;
                    back_energy[idx] = 0;
                }
            }
        }

        // Energy tracking: use the carried-forward back_energy (exact, no recomputation).
        // back_energy already holds the exact energy from the previous step's end.
        // It was initialized in Atmosphere::new / new_filled_in / from_parts.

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

        displaced || any_air_moved || any_heat_moved
    };

    atmos.dirty = any_activity;
    if any_activity {
        atmos.mix_everywhere();
    }
}

/// Flow and heat between two tiles on different grids that touch across a
/// dock (the two port tiles), with the same rules as neighbours on one grid
/// (steps 2 and 4 of [`atmosphere_step`]), from the values at the start of
/// the exchange. Does nothing unless both tiles hold air, or when the flow
/// and heat would be too small to wake a step ([`WAKE_FLOW`]: the mixing
/// pass evens out such small differences). Amounts and energy are
/// conserved. Returns whether anything moved; if so, both sides are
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
        atmos.mix_at(idx);
    }
    share_unsettled(a, b);
    true
}

/// Total amount at index (sum over gases).
fn total_amount(amounts: &[Vec<u32>], idx: usize) -> u64 {
    amounts.iter().map(|row| row[idx] as u64).sum()
}

/// Flow between two adjacent tiles that both hold air.
///
/// Returns `true` if at least [`WAKE_FLOW`] moved.
/// The indices of the tiles beside `(x, y)` that hold air, in the order
/// left, right, up, down.
fn air_neighbours(
    tile_map: &TileMap,
    x: usize,
    y: usize,
    width: usize,
    height: usize,
) -> Vec<usize> {
    let mut out = Vec::with_capacity(4);
    let mut add = |nx: usize, ny: usize| {
        if holds_air(tile_map, nx as u16, ny as u16) {
            out.push(ny * width + nx);
        }
    };
    if x > 0 {
        add(x - 1, y);
    }
    if x + 1 < width {
        add(x + 1, y);
    }
    if y > 0 {
        add(x, y - 1);
    }
    if y + 1 < height {
        add(x, y + 1);
    }
    out
}

/// Push all of tile `from`'s gas and energy out to the tiles `to`, shared
/// evenly, remainders to the first ones. What doesn't fit (a `u32` or
/// `u64` already full) stays and is cleared with the tile. Returns whether
/// anything moved.
fn displace(amounts: &mut [Vec<u32>], energy: &mut [u64], from: usize, to: &[usize]) -> bool {
    let k = to.len() as u64;
    if k == 0 {
        return false;
    }
    let mut moved = false;
    for row in amounts.iter_mut() {
        let all = u64::from(row[from]);
        for (i, &dst) in to.iter().enumerate() {
            let share = all / k + u64::from((i as u64) < all % k);
            moved |= move_gas(row, from, dst, share) > 0;
        }
    }
    let all = energy[from];
    for (i, &dst) in to.iter().enumerate() {
        let share = all / k + u64::from((i as u64) < all % k);
        move_energy(energy, from, dst, share);
    }
    moved
}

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

    // Higher n*T is the "hotter/more pressurized" side. `u128`: a total of
    // several `u32` gases times a `u32` temperature can pass `u64`.
    let prod_a = u128::from(n_a) * u128::from(t_a);
    let prod_b = u128::from(n_b) * u128::from(t_b);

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

    let numerator = u128::from(n_src) * u128::from(t_src) - u128::from(n_dst) * u128::from(t_dst);
    // x <= n_src / 2, so it fits in u64.
    let x = (numerator / (2 * u128::from(t_src))) as u64;
    let flow = x / FLOW_DIVISOR;

    if flow == 0 {
        return false;
    }

    // Split flow across gases in proportion to src's mix at start of step.
    // Remainder goes to the largest gas. Each take is capped by what src
    // still holds and by the room left in dst's `u32`, so no gas is made
    // or lost; `moved` is what actually went.
    let mut remaining = flow;
    let mut moved = 0u64;
    for (src_row, dst_row) in start_amounts.iter().zip(amounts.iter_mut()) {
        let share = share_of(flow, src_row[src_idx], n_src);
        let take = move_gas(dst_row, src_idx, dst_idx, share);
        moved += take;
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
        moved += move_gas(&mut amounts[largest_g], src_idx, dst_idx, remaining);
    }

    // Energy moves with the air that actually went, at src's temperature.
    move_energy(energy, src_idx, dst_idx, moved.saturating_mul(t_src));

    moved >= WAKE_FLOW
}

/// The least air one flow moves for the step to count as still moving.
/// Smaller flows still happen while the step runs, but don't keep it
/// awake: what is left (under a thousandth of a tile's air) evens out in
/// the mixing pass (`super::mixing`). Without this, breathing and life
/// support, which always leave such small differences, would keep every
/// level stepping every tick.
pub const WAKE_FLOW: u64 = 64;

/// The least temperature difference, in hundredths of a kelvin, between
/// neighbours for heat moving between them to keep the step awake.
pub const WAKE_HEAT_CK: u64 = 10;

/// `flow`'s share for a gas with `amount` of the tile's `total`, rounded
/// down (`u128`, so it cannot overflow).
fn share_of(flow: u64, amount: u32, total: u64) -> u64 {
    if total == 0 {
        return 0;
    }
    (u128::from(flow) * u128::from(amount) / u128::from(total)) as u64
}

/// Move up to `want` of one gas from tile `from` to tile `to` of `row`,
/// capped by what `from` holds and by the room left in `to`. Returns how
/// much moved: gas is never made or lost.
pub(super) fn move_gas(row: &mut [u32], from: usize, to: usize, want: u64) -> u64 {
    let room = u32::MAX - row[to];
    let take = want.min(u64::from(row[from])).min(u64::from(room)) as u32;
    row[from] -= take;
    row[to] += take;
    u64::from(take)
}

/// Move up to `want` energy from tile `from` to tile `to`, capped by what
/// `from` holds and by the room left in `to`: what one tile loses the other
/// gains, so energy is never made or lost.
pub(super) fn move_energy(energy: &mut [u64], from: usize, to: usize, want: u64) {
    let q = want.min(energy[from]).min(u64::MAX - energy[to]);
    energy[from] -= q;
    energy[to] += q;
}

/// Heat exchange between two adjacent tiles that both hold air.
///
/// Returns `true` if heat moved across at least [`WAKE_HEAT_CK`].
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
    // u128: a total of several gases times a temperature can pass u64.
    let q = u128::from(n_min) * u128::from(temp_diff) / u128::from(2 * FLOW_DIVISOR);
    let q = u64::try_from(q).unwrap_or(u64::MAX);

    if q == 0 {
        return false;
    }

    // Move heat energy from hot to cold, never more than the hot tile has.
    move_energy(energy, hot_idx, cold_idx, q);

    temp_diff >= WAKE_HEAT_CK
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
    let mut lost = 0u64;
    for (src_row, dst_row) in start_amounts.iter().zip(amounts.iter_mut()) {
        let share = share_of(flow, src_row[idx], n);
        let take = share.min(u64::from(dst_row[idx]));
        dst_row[idx] -= take as u32;
        lost += take;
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
        let row = &mut amounts[largest_g];
        let take = remaining.min(u64::from(row[idx]));
        row[idx] -= take as u32;
        lost += take;
    }

    // The air that actually left takes its energy with it.
    energy[idx] = energy[idx].saturating_sub(lost.saturating_mul(t));

    lost > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- Conservation when a move is capped ---
    // With FLOW_DIVISOR = 8 a tile sends at most 1/16 of its air across each
    // side, so these caps never bind in a normal step; the helpers are
    // called directly with states a step cannot make, to show that a capped
    // move still makes and loses nothing.

    #[test]
    fn flow_moves_no_energy_when_no_gas_can_move() {
        // Start of step says tile 0 has air; it has since been drained.
        let start = vec![vec![1_000, 0]];
        let mut amounts = vec![vec![0, 0]];
        let mut energy = [30_000_000, 0];
        let moved = flow_between(&mut amounts, &start, &[30_000, 30_000], &mut energy, 0, 1);
        assert!(!moved);
        assert_eq!(energy, [30_000_000, 0], "energy goes only with gas");
    }

    #[test]
    fn flow_never_moves_more_energy_than_the_source_has() {
        let start = vec![vec![1_000, 0]];
        let mut amounts = start.clone();
        let mut energy = [100, 0];
        // Too little moves to keep a step awake (`WAKE_FLOW`), but it moves.
        let woke = flow_between(&mut amounts, &start, &[30_000, 0], &mut energy, 0, 1);
        assert!(!woke);
        assert!(amounts[0][1] > 0, "some went");
        assert_eq!(energy[0] + energy[1], 100, "no energy made");
    }

    #[test]
    fn flow_into_a_nearly_full_tile_stops_at_u32_max() {
        let start = vec![vec![1_000, u32::MAX - 10]];
        let mut amounts = start.clone();
        let mut energy = [4_000_000_000_000, u64::from(u32::MAX - 10)];
        let before = energy[0] + energy[1];
        // Ten move: too few to keep a step awake (`WAKE_FLOW`).
        let woke = flow_between(&mut amounts, &start, &[4_000_000_000, 1], &mut energy, 0, 1);
        assert!(!woke);
        assert_eq!(amounts[0], vec![990, u32::MAX], "only the room left moves");
        assert_eq!(energy[0] + energy[1], before);
    }

    #[test]
    fn heat_never_moves_more_energy_than_the_hot_tile_has() {
        let start = vec![vec![1_000, 1_000]];
        let mut energy = [5, 0];
        assert!(heat_exchange(&mut energy, &start, &[30_000, 0], 0, 1));
        assert_eq!(energy, [0, 5]);
    }
}
