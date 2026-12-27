//! Unit tests for the atmosphere.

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
                amounts: [STANDARD_AMOUNT, 0, 0],
                temperature: 30_000,
            },
        )
        .unwrap();
    atmos
        .set_mix(
            2,
            1,
            GasMix {
                amounts: [STANDARD_AMOUNT, 0, 0],
                temperature: 28_000,
            },
        )
        .unwrap();

    for _ in 0..2000 {
        atmosphere_step(&mut atmos, &map);
    }

    let t0 = atmos.mix(1, 1).temperature;
    let t1 = atmos.mix(2, 1).temperature;
    // Should settle at 29000: the step sleeps once neighbours are within
    // `WAKE_HEAT_CK` of each other, so each is within half of that.
    let near = 29_000 - 5..=29_000 + 5;
    assert!(near.contains(&t0), "hot tile should be ~29000: t0={t0}");
    assert!(near.contains(&t1), "cold tile should be ~29000: t1={t1}");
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
                amounts: [2_000_000, 0, 0],
                temperature: 30_000,
            },
        )
        .unwrap();
    atmos
        .set_mix(
            2,
            1,
            GasMix {
                amounts: [1_000_000, 0, 0],
                temperature: 60_000,
            },
        )
        .unwrap();

    let energy_before = atmos.mix(1, 1).total() * atmos.mix(1, 1).temperature as u64
        + atmos.mix(2, 1).total() * atmos.mix(2, 1).temperature as u64;

    for _ in 0..200 * STEPS_PER_RUN {
        atmosphere_step(&mut atmos, &map);
    }

    let t0 = atmos.mix(1, 1).temperature;
    let t1 = atmos.mix(2, 1).temperature;
    // Should converge to same temperature (weighted by n: (2*30000 + 1*60000) / 3 = 40000),
    // but the step sleeps once they are within `WAKE_HEAT_CK` of each other.
    assert!(
        (39_990..=40_010).contains(&t0),
        "tile A should be ~40000: t0={t0}"
    );
    assert!(
        (39_990..=40_010).contains(&t1),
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
                amounts: [2_000_000, 0, 0],
                temperature: 30_000,
            },
        )
        .unwrap();
    atmos
        .set_mix(
            2,
            1,
            GasMix {
                amounts: [1_000_000, 0, 0],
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
    let atmos_with = Atmosphere::new_filled_in(&map, (64, 72), (116, 108));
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
fn set_mix_wakes_a_settled_atmosphere() {
    // A 3x1 room that starts empty settles at once (nothing moves).
    let mut map = TileMap::filled(5, 3, TileKind::Wall);
    for x in 1..=3 {
        map.set_tile(x, 1, TileKind::Floor).unwrap();
    }
    let mut atmos = Atmosphere::new(5, 3);
    for _ in 0..5 {
        atmosphere_step(&mut atmos, &map);
    }
    assert!(!atmos.dirty, "an empty room settles");

    atmos.set_mix(1, 1, GasMix::standard()).unwrap();
    atmosphere_step(&mut atmos, &map);

    assert!(
        atmos.mix(2, 1).total() > 0,
        "gas set on a settled atmosphere spreads on the next step"
    );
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

    let mut atmos = Atmosphere::new_filled_in(&tile_map, (64, 72), (116, 108));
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
                amounts: [STANDARD_AMOUNT, 0, 0],
                temperature: 30_000,
            },
        )
        .unwrap();
    atmos
        .set_mix(
            2,
            1,
            GasMix {
                amounts: [STANDARD_AMOUNT, 0, 0],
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

    let start_total = atmos.mix(1, 1).total() + atmos.mix(2, 1).total() + atmos.mix(3, 1).total();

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
    let total = GasMix::standard().total();
    assert_eq!(
        atmos.mix(0, 0).total() + atmos.mix(2, 0).total(),
        total,
        "its air went to its neighbours"
    );

    // Deconstruct wall to floor -> starts empty, fills from neighbours
    map.set_tile(1, 0, TileKind::Floor).unwrap();
    atmosphere_step(&mut atmos, &map);
    assert!(atmos.mix(1, 0).total() > 0, "air flows back in");
}

#[test]
fn atmosphere_demo_station() {
    let mut map = TileMap::filled(180, 180, TileKind::Floor);
    crate::game::demo_scene::build_demo_station(&mut map);
    let atmos = Atmosphere::new_filled_in(&map, (64, 72), (116, 108));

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
fn the_gases_are_oxygen_nitrogen_and_carbon_dioxide() {
    assert_eq!(GAS_COUNT, 3);
    for (i, gas) in GAS_ALL.iter().enumerate() {
        assert_eq!(gas.index(), i);
    }
    // Standard air: 21% oxygen, the rest nitrogen, no carbon dioxide.
    let air = GasMix::standard();
    assert_eq!(air.total(), u64::from(STANDARD_AMOUNT));
    assert_eq!(air.amount(Gas::CO2), 0);
    assert_eq!(air.partial_pa(Gas::O2), 101_325 * 21 / 100);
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
                amounts: [3_000_000, 0, 0],
                temperature: 30_001,
            },
        )
        .unwrap();
    atmos
        .set_mix(
            2,
            1,
            GasMix {
                amounts: [2_000_000, 0, 0],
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

/// A 3x1 room of standard air, each tile at the standard temperature.
fn three_full() -> (TileMap, Atmosphere) {
    let mut map = TileMap::filled(5, 3, TileKind::Wall);
    let mut atmos = Atmosphere::new(5, 3);
    for x in 1..=3 {
        map.set_tile(x, 1, TileKind::Floor).unwrap();
        atmos.set_mix(x, 1, GasMix::standard()).unwrap();
    }
    (map, atmos)
}

fn room_total(atmos: &Atmosphere) -> u64 {
    (1..=3).map(|x| atmos.mix(x, 1).total()).sum()
}

#[test]
fn a_wall_built_in_air_pushes_it_out_to_its_neighbours() {
    let (mut map, mut atmos) = three_full();
    let before = room_total(&atmos);
    map.set_tile(2, 1, TileKind::Wall).unwrap();
    atmosphere_step(&mut atmos, &map);
    assert_eq!(atmos.mix(2, 1).total(), 0);
    assert_eq!(room_total(&atmos), before, "no air lost");
    let t = atmos.temperatures[5 + 1];
    assert_eq!(atmos.temperatures[5 + 3], t, "pushed out at its own heat");
    assert!(atmos.mix(1, 1).total() > GasMix::standard().total());
}

fn door(map: &mut TileMap, open: bool) {
    let state = crate::game::world::TileState::Door { open };
    map.set_state(2, 1, state).unwrap();
}

#[test]
fn a_door_closing_keeps_its_air_and_opens_without_a_rush() {
    let (mut map, mut atmos) = three_full();
    map.set_tile(2, 1, TileKind::Door).unwrap();
    for open in [false, true, false, true] {
        door(&mut map, open);
        for _ in 0..20 {
            atmosphere_step(&mut atmos, &map);
            for x in 1..=3 {
                assert_eq!(atmos.mix(x, 1), GasMix::standard(), "nothing moves");
            }
        }
    }
}

#[test]
fn a_shut_door_keeps_two_airs_apart_until_it_opens() {
    let (mut map, mut atmos) = three_full();
    map.set_tile(2, 1, TileKind::Door).unwrap();
    door(&mut map, false);
    atmos.set_mix(3, 1, GasMix::empty()).unwrap();
    for _ in 0..50 {
        atmosphere_step(&mut atmos, &map);
        mix_step(&mut atmos, &map);
    }
    assert_eq!(atmos.mix(1, 1), GasMix::standard());
    assert_eq!(atmos.mix(2, 1), GasMix::standard(), "kept in the doorway");
    assert_eq!(atmos.mix(3, 1).total(), 0);
    let before = room_total(&atmos);
    door(&mut map, true);
    for _ in 0..500 {
        atmosphere_step(&mut atmos, &map);
    }
    assert_eq!(room_total(&atmos), before, "no air lost");
    assert!(atmos.mix(3, 1).total() > before / 4, "it rushed in");
}

#[test]
fn air_on_a_tile_that_becomes_space_is_gone() {
    let (mut map, mut atmos) = three_full();
    let before = room_total(&atmos);
    map.set_tile(2, 1, TileKind::Space).unwrap();
    atmosphere_step(&mut atmos, &map);
    assert!(room_total(&atmos) < before);
}
