//! Tests of the gases mixing on their own.

use super::*;
use crate::game::atmosphere::{atmosphere_step, Gas, GasMix};
use crate::game::world::TileKind;

/// A row of `n` floor tiles in a 1-high map, standard air on each.
fn row(n: u16) -> (Atmosphere, TileMap) {
    let map = TileMap::filled(n, 1, TileKind::Floor);
    (Atmosphere::new_filled(&map), map)
}

fn sum(atmos: &Atmosphere, n: u16, gas: Gas) -> u64 {
    (0..n).map(|x| u64::from(atmos.mix(x, 0).amount(gas))).sum()
}

fn energy(atmos: &Atmosphere) -> u64 {
    atmos.energy().iter().sum()
}

#[test]
fn carbon_dioxide_breathed_out_spreads_at_even_pressure() {
    let (mut atmos, map) = row(5);
    atmos.convert_gas(0, 0, Gas::O2, Gas::CO2, 100_000);
    let before = (
        sum(&atmos, 5, Gas::O2),
        sum(&atmos, 5, Gas::CO2),
        energy(&atmos),
    );
    // The pressure step finds nothing to do: the totals are even.
    crate::game::atmosphere::atmosphere_step(&mut atmos, &map);
    assert_eq!(atmos.mix(4, 0).amount(Gas::CO2), 0);
    for _ in 0..40 {
        mix_step(&mut atmos, &map);
    }
    let far = atmos.mix(4, 0).amount(Gas::CO2);
    assert!(far > 10_000, "it reached the far end: {far}");
    assert!(atmos.mix(0, 0).amount(Gas::CO2) < 40_000);
    let after = (
        sum(&atmos, 5, Gas::O2),
        sum(&atmos, 5, Gas::CO2),
        energy(&atmos),
    );
    assert_eq!(after, before, "no gas or energy made or lost");
}

#[test]
fn a_pass_is_skipped_once_the_air_is_even_until_it_changes() {
    let (mut atmos, map) = row(3);
    // Fresh air is even: the first pass moves nothing, and the next skips.
    assert!(!mix_step(&mut atmos, &map));
    assert!(!mix_step(&mut atmos, &map));
    atmos.add_gas(1, 0, Gas::O2, 50_000);
    assert!(mix_step(&mut atmos, &map), "oxygen added spreads");
    assert!(atmos.mix(0, 0).amount(Gas::O2) > GasMix::standard().amount(Gas::O2));
}

#[test]
fn gas_doesnt_mix_through_a_wall() {
    let mut map = TileMap::filled(3, 1, TileKind::Floor);
    map.set_tile(1, 0, TileKind::Wall).unwrap();
    let mut atmos = Atmosphere::new_filled(&map);
    atmos.convert_gas(0, 0, Gas::O2, Gas::CO2, 100_000);
    for _ in 0..20 {
        mix_step(&mut atmos, &map);
    }
    assert_eq!(atmos.mix(2, 0).amount(Gas::CO2), 0);
    assert_eq!(atmos.mix(0, 0).amount(Gas::CO2), 100_000);
}

#[test]
fn gases_mix_across_two_atmospheres() {
    let (mut a, a_map) = row(1);
    let (mut b, b_map) = row(1);
    a.convert_gas(0, 0, Gas::O2, Gas::CO2, 80_000);
    assert!(mix_across(&mut a, &a_map, (0, 0), &mut b, &b_map, (0, 0)));
    let moved = b.mix(0, 0).amount(Gas::CO2);
    assert_eq!(moved, 80_000 / 8);
    assert_eq!(a.mix(0, 0).amount(Gas::CO2) + moved, 80_000);
    assert_eq!(a.mix(0, 0).total() + b.mix(0, 0).total(), 2 * 1_000_000);
}

/// The pass looks only where the air changed and where it last moved gas,
/// and gives exactly what passes over the whole level give.
#[test]
fn a_pass_near_the_changes_matches_a_pass_everywhere() {
    let map = TileMap::filled(12, 9, TileKind::Floor);
    let mut near = Atmosphere::new_filled(&map);
    mix_step(&mut near, &map);
    let mut everywhere = near.clone();
    for pass in 0..60u16 {
        if pass % 7 == 0 {
            for atmos in [&mut near, &mut everywhere] {
                atmos.convert_gas(pass % 12, pass % 9, Gas::O2, Gas::CO2, 20_000);
                atmos.take_gas(11 - pass % 12, 8 - pass % 9, Gas::N2, 9_000);
            }
        }
        everywhere.mix_everywhere();
        assert_eq!(mix_step(&mut near, &map), mix_step(&mut everywhere, &map));
        assert_eq!(near.amounts, everywhere.amounts, "pass {pass}");
        assert_eq!(near.temperatures, everywhere.temperatures, "pass {pass}");
    }
}

/// On even air, one breath out makes the next pass look only round it.
#[test]
fn a_change_on_even_air_is_mixed_where_it_happened() {
    let map = TileMap::filled(12, 9, TileKind::Floor);
    let mut atmos = Atmosphere::new_filled(&map);
    mix_step(&mut atmos, &map);
    assert!(!atmos.mix_marks.any(), "even air: nothing to look at");
    let marked = |a: &Atmosphere| (0..12 * 9).filter(|&i| a.mix_marks.at(i)).count();
    atmos.convert_gas(5, 4, Gas::O2, Gas::CO2, 20_000);
    assert_eq!(marked(&atmos), 3, "the tile, with each of its neighbours");
    assert!(mix_step(&mut atmos, &map));
    // It and its four neighbours, now each with theirs.
    assert_eq!(marked(&atmos), 10);
}

/// A pressure step that moves too little to stay awake still leaves gases
/// uneven, so the next pass looks everywhere, as it does after a load.
#[test]
fn the_step_that_settles_leaves_the_gases_to_mix() {
    let map = TileMap::filled(12, 9, TileKind::Floor);
    let mut atmos = Atmosphere::new_filled(&map);
    atmosphere_step(&mut atmos, &map);
    mix_step(&mut atmos, &map);
    let mut mix = atmos.mix(5, 4);
    mix.amounts[1] += 80;
    atmos.set_mix(5, 4, mix).unwrap();
    atmosphere_step(&mut atmos, &map);
    assert!(atmos.settled(&map), "it moved too little to go on");
    assert!((0..12 * 9).all(|i| atmos.mix_marks.at(i)));
}
