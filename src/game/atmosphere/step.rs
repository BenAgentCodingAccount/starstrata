//! One atmosphere step: air flow, leaks to space and heat between tiles,
//! all in integer maths that makes and loses no gas or energy.

use super::heat::share_unsettled;
use super::shaped::Joint;
use super::*;

/// One atmosphere step: equalise between neighbours, leak to space, move temperature with air, and exchange heat.
///
/// All integer maths. Runs in place using back buffers, and visits only the tiles that hold air
/// (`air_tiles.rs`), so it costs what the air costs, not the map.
///
/// 1. Tiles that don't hold air are set to empty first (newly built wall, new Space).
///    A wall pushes its air and energy out to its neighbours that hold air,
///    shared evenly (remainders to the first, in the order left, right, up, down); only
///    with no such neighbour is it lost. Air on a tile that became Space is gone.
///    A closed door or airlock keeps what was in it, shut off from both sides
///    ([`keeps_air`]), so opening it between two like rooms moves nothing.
/// 2. For each pair of horizontal/vertical neighbours that both hold air, in fixed row-major order
///    (right and down neighbour of each tile), work from values at the **start** of the step:
///    - Let `a` be the side with higher `total × temperature`, `b` the other.
///    - Amount to equalise: `x = (nA·TA − nB·TB) / (2·TA)`.
///    - Move `x / FLOW_DIVISOR` from `a` to `b`, rounding toward zero.
///    - Split across gases in proportion to `a`'s mix, remainder to largest gas.
///    - Where something fills part of either (`shaped.rs`), `n` counts by the room there is, and
///      only the open part of the side between them lets air and heat by.
/// 3. For each air-holding tile beside a Space tile, lose `n / LEAK_DIVISOR` per Space neighbour:
///    vacuum pulls twice as hard as an empty tile would. This air is gone. Map edge is NOT a leak: only actual Space tiles.
/// 4. Heat exchange between neighbours that both hold air (same row-major order as flow):
///    - `q = min(nA, nB) × (T_hot − T_cold) / HEAT_DIVISOR`, in `u64`, rounded toward zero.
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
    // Early exit: if the tile map hasn't changed and no air/heat is moving, skip.
    let settled = atmos.tile_map_gen == tile_map.air_generation() && !atmos.dirty;
    #[cfg(test)]
    let settled = settled && !atmos.disable_early_exit;
    if settled {
        return;
    }
    atmos.tile_map_gen = tile_map.air_generation();
    // Air left on tiles that no longer hold any goes first.
    let changed = atmos.air.refresh(tile_map);
    let displaced = (changed || atmos.stray_air) && clear_solid_tiles(atmos, tile_map);
    atmos.stray_air = false;
    atmos.snapshot(atmos.air.span());
    let moved = move_air(atmos, covered);
    atmos.dirty = displaced || moved;
    // Even the step that settles moves small amounts (below `WAKE_FLOW`),
    // and may leave gases uneven anywhere.
    atmos.mix_everywhere();
}

/// Step 1: empty every tile that holds no air, a wall's air pushed out to
/// its neighbours, but for closed doors ([`keeps_air`]). Returns whether any
/// was pushed out.
fn clear_solid_tiles(atmos: &mut Atmosphere, tile_map: &TileMap) -> bool {
    let (width, height) = (usize::from(atmos.width), usize::from(atmos.height));
    let mut displaced = false;
    for idx in 0..width * height {
        if atmos.air.mask[idx] {
            continue;
        }
        let (x, y) = (idx % width, idx / width);
        let kind = tile_map.tile(x as u16, y as u16);
        if kind.is_some_and(keeps_air) {
            continue;
        }
        if total_amount(&atmos.amounts, idx) > 0 && kind != Some(TileKind::Space) {
            let to = air_neighbours(tile_map, x, y, width, height);
            displaced |= displace(&mut atmos.amounts, &mut atmos.back_energy, idx, &to);
        }
        atmos.amounts.iter_mut().for_each(|a| a[idx] = 0);
        atmos.temperatures[idx] = 0;
        atmos.back_energy[idx] = 0;
    }
    displaced
}

/// Steps 2 to 6 over the tiles that hold air, in row-major order, from the
/// snapshot of the start of the step. Returns whether enough air or heat
/// moved to step again.
fn move_air(atmos: &mut Atmosphere, covered: &[crate::game::dock::PortSide]) -> bool {
    let width = usize::from(atmos.width);
    let Atmosphere {
        amounts,
        temperatures,
        back_amounts,
        back_temperatures,
        back_energy,
        air,
        ..
    } = &mut *atmos;
    let mut moved = false;
    for tile in &air.tiles {
        let idx = tile.idx;
        let [right, down] = air.joints(tile);
        for (joined, beside, joint) in
            [(tile.right, idx + 1, right), (tile.down, idx + width, down)]
        {
            if joined {
                moved |= flow_between(
                    amounts,
                    back_amounts,
                    back_temperatures,
                    back_energy,
                    (idx, beside),
                    joint,
                );
                moved |= heat_exchange(
                    back_energy,
                    back_amounts,
                    back_temperatures,
                    (idx, beside),
                    joint,
                );
            }
        }
        for _ in 0..tile.leaks(width, covered) {
            moved |= leak_to_space(amounts, back_amounts, back_temperatures, back_energy, idx);
        }
    }
    // Temperature from energy: T = E / n for n > 0, else T = 0.
    for tile in &air.tiles {
        let idx = tile.idx;
        let total = total_amount(amounts, idx);
        temperatures[idx] = back_energy[idx].checked_div(total).unwrap_or(0) as u32;
    }
    moved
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
    let joint = Joint::PLAIN;
    let flowed = flow_between(&mut amounts, &start, &temps, &mut energy, (0, 1), joint);
    let heated = heat_exchange(&mut energy, &start, &temps, (0, 1), joint);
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

/// The indices of the tiles beside `(x, y)` that hold air, in the order
/// left, right, up, down.
fn air_neighbours(
    tile_map: &TileMap,
    x: usize,
    y: usize,
    width: usize,
    height: usize,
) -> Vec<usize> {
    let sides = [
        (3, x.checked_sub(1), Some(y)),
        (1, Some(x + 1).filter(|&x| x < width), Some(y)),
        (0, Some(x), y.checked_sub(1)),
        (2, Some(x), Some(y + 1).filter(|&y| y < height)),
    ];
    let to = sides.into_iter().filter_map(|(side, nx, ny)| {
        let (nx, ny) = (nx?, ny?);
        let open =
            holds_air(tile_map, nx as u16, ny as u16) && tile_map.gap(x as u16, y as u16, side) > 0;
        open.then_some(ny * width + nx)
    });
    to.collect()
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

/// Flow between two adjacent tiles that both hold air, joined as `joint`
/// tells.
///
/// Returns `true` if at least [`WAKE_FLOW`] moved.
fn flow_between(
    amounts: &mut [Vec<u32>],
    start_amounts: &[Vec<u32>],
    start_temps: &[u32],
    energy: &mut [u64],
    (idx_a, idx_b): (usize, usize),
    joint: Joint,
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
    // Each is weighed by the other's room: what is squeezed pushes harder.
    let mut prod_a = u128::from(n_a) * u128::from(t_a);
    let mut prod_b = u128::from(n_b) * u128::from(t_b);
    let is_plain = joint.rooms == Joint::PLAIN.rooms;
    if !is_plain {
        prod_a *= u128::from(joint.rooms[1]);
        prod_b *= u128::from(joint.rooms[0]);
    }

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
    // With rooms rA and rB: x = (nA*TA*rB - nB*TB*rA) / (TA * (rA + rB)).
    if t_src == 0 {
        return false;
    }

    let numerator = prod_a.abs_diff(prod_b);
    let share = if is_plain {
        2
    } else {
        joint.rooms.iter().sum()
    };
    // x <= n_src, so it fits in u64.
    let x = divide(numerator, share * t_src);
    let flow = joint.through(x / FLOW_DIVISOR);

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
    divide(u128::from(flow) * u128::from(amount), total)
}

/// `a / b`, where the answer fits `u64`. In the usual case `a` does too,
/// and dividing as `u64` is several times faster.
fn divide(a: u128, b: u64) -> u64 {
    match u64::try_from(a) {
        Ok(a) => a / b,
        Err(_) => (a / u128::from(b)) as u64,
    }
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
/// `q = min(nA, nB) × (T_hot − T_cold) / HEAT_DIVISOR` in `u64`, rounded toward zero.
fn heat_exchange(
    energy: &mut [u64],
    start_amounts: &[Vec<u32>],
    start_temps: &[u32],
    (idx_a, idx_b): (usize, usize),
    joint: Joint,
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
    let q = u128::from(n_min) * u128::from(temp_diff) / u128::from(HEAT_DIVISOR);
    let q = joint.through(u64::try_from(q).unwrap_or(u64::MAX / 64));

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

    let flow = n / LEAK_DIVISOR;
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
    // A tile sends at most 1/8 of its air across each side, so these caps never bind in a normal step; the helpers are
    // called directly with states a step cannot make, to show that a capped
    // move still makes and loses nothing.

    #[test]
    fn flow_moves_no_energy_when_no_gas_can_move() {
        // Start of step says tile 0 has air; it has since been drained.
        let start = vec![vec![1_000, 0]];
        let mut amounts = vec![vec![0, 0]];
        let mut energy = [30_000_000, 0];
        let moved = flow_between(
            &mut amounts,
            &start,
            &[30_000, 30_000],
            &mut energy,
            (0, 1),
            Joint::PLAIN,
        );
        assert!(!moved);
        assert_eq!(energy, [30_000_000, 0], "energy goes only with gas");
    }

    #[test]
    fn flow_never_moves_more_energy_than_the_source_has() {
        let start = vec![vec![400, 0]];
        let mut amounts = start.clone();
        let mut energy = [100, 0];
        // Too little moves to keep a step awake (`WAKE_FLOW`), but it moves.
        let woke = flow_between(
            &mut amounts,
            &start,
            &[30_000, 0],
            &mut energy,
            (0, 1),
            Joint::PLAIN,
        );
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
        let woke = flow_between(
            &mut amounts,
            &start,
            &[4_000_000_000, 1],
            &mut energy,
            (0, 1),
            Joint::PLAIN,
        );
        assert!(!woke);
        assert_eq!(amounts[0], vec![990, u32::MAX], "only the room left moves");
        assert_eq!(energy[0] + energy[1], before);
    }

    #[test]
    fn heat_never_moves_more_energy_than_the_hot_tile_has() {
        let start = vec![vec![1_000, 1_000]];
        let mut energy = [5, 0];
        assert!(heat_exchange(
            &mut energy,
            &start,
            &[30_000, 0],
            (0, 1),
            Joint::PLAIN
        ));
        assert_eq!(energy, [0, 5]);
    }
}
