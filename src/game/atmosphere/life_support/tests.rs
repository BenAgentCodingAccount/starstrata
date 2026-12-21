//! Tests of life support and breathing in a sealed room: breathing turns
//! oxygen into carbon dioxide, a powered scrubber and oxygen generator
//! keep the air good, and without power it goes bad and hurts.

use bevy_ecs::entity::Entity;

use super::*;
use crate::game::atmosphere::{GasMix, STANDARD_AMOUNT};
use crate::game::medical::Body;
use crate::game::test_support::*;
use crate::game::world::{Decoration, Position, SubfloorKind, TileKind, TileMap};
use crate::game::GameEngine;

/// A sealed room, walls on x 1..=8 and y 1..=8, of standard air: a cable
/// along y = 5 with a scrubber at (2, 4) and an oxygen generator at (3, 4)
/// on it, and, if `powered`, a reactor in the corner (6..=7, 6..=7). One
/// crew member stands at (4, 3).
fn room(powered: bool) -> (GameEngine, Entity) {
    let mut map = TileMap::filled(10, 10, TileKind::Floor);
    for i in 1..=8 {
        for (x, y) in [(i, 1), (i, 8), (1, i), (8, i)] {
            map.set_tile(x, y, TileKind::Wall).unwrap();
        }
    }
    for x in 2..=7 {
        map.lay(x, 5, SubfloorKind::Cable).unwrap();
    }
    map.set_tile(2, 4, TileKind::Scrubber).unwrap();
    map.set_tile(3, 4, TileKind::OxygenGenerator).unwrap();
    let mut engine = GameEngine::new(map);
    if powered {
        engine.spawn_with_id((Position::primary(6, 7), Decoration { kind: 1 }));
    }
    let level = engine.base_level_mut();
    level.atmos = Atmosphere::new_filled(&level.tile_map);
    spawn_crew_at(&mut engine, 4, 3);
    let who = crew_entity_at(&mut engine, 4, 3).unwrap();
    // Stay put: nothing to do here anyway.
    engine
        .ecs
        .entity_mut(who)
        .remove::<crate::game::world::Routine>();
    engine.tick();
    (engine, who)
}

/// How much of `gas` the room holds.
fn in_room(engine: &GameEngine, gas: Gas) -> u64 {
    let atmos = &engine.base_level().atmos;
    let mut sum = 0;
    for y in 2..=7 {
        for x in 2..=7 {
            sum += u64::from(atmos.mix(x, y).amount(gas));
        }
    }
    sum
}

/// The carbon dioxide's pressure where the crew member stands.
fn co2_pa_at(engine: &GameEngine, who: Entity) -> u64 {
    let at = *engine.ecs.get::<Position>(who).unwrap();
    engine
        .base_level()
        .atmos
        .mix(at.x, at.y)
        .partial_pa(Gas::CO2)
}

fn oxy(engine: &GameEngine, who: Entity) -> u32 {
    engine.ecs.get::<Body>(who).unwrap().oxy
}

fn ticks(engine: &mut GameEngine, n: u32) {
    for _ in 0..n {
        engine.tick();
    }
}

#[test]
fn breathing_turns_oxygen_into_carbon_dioxide() {
    let (mut engine, _) = room(false);
    let b = engine.defs().medical.breathing.clone();
    let (o2, n2, co2) = (
        in_room(&engine, Gas::O2),
        in_room(&engine, Gas::N2),
        in_room(&engine, Gas::CO2),
    );
    let n = 50;
    ticks(&mut engine, n * b.exhale_every);
    let breaths = u64::from(n * b.exhale_amount);
    assert_eq!(in_room(&engine, Gas::CO2), co2 + breaths);
    assert_eq!(in_room(&engine, Gas::O2), o2 - breaths);
    assert_eq!(in_room(&engine, Gas::N2), n2, "nitrogen is never breathed");
}

#[test]
fn a_powered_scrubber_and_oxygen_generator_keep_the_room_fresh() {
    let (mut engine, who) = room(true);
    let o2 = in_room(&engine, Gas::O2);
    // Without power, 6000 ticks of breathing would put 6000 x 170 =
    // 1 020 000 carbon dioxide in the room. Powered, the scrubber takes it
    // as it comes and the generator makes the oxygen back.
    ticks(&mut engine, 3000);
    let early = (in_room(&engine, Gas::CO2), in_room(&engine, Gas::O2));
    ticks(&mut engine, 3000);
    let late = (in_room(&engine, Gas::CO2), in_room(&engine, Gas::O2));
    assert!(late.0 < 20_000, "carbon dioxide {late:?}");
    assert!(
        late.0 <= early.0 + 2_000,
        "levelled off: {early:?} then {late:?}"
    );
    // Oxygen stays within 2% of standard air's, and no more than it.
    assert!(
        late.1 + o2 / 50 > o2 && late.1 <= o2,
        "oxygen {o2} then {late:?}"
    );
    assert!(
        late.1 + 10_000 >= early.1,
        "levelled off: {early:?} then {late:?}"
    );
    assert!(co2_pa_at(&engine, who) < 1_000);
    assert_eq!(oxy(&engine, who), 0, "never short of breath");
}

#[test]
fn without_power_the_air_goes_bad_and_hurts() {
    let (mut engine, who) = room(false);
    // Ten times the breath, so the air goes bad in a short test.
    engine
        .ecs
        .resource_mut::<crate::game::defs::Defs>()
        .medical
        .breathing
        .exhale_amount *= 10;
    let first_tier = engine.defs().medical.breathing.hypercapnia[0].0;
    ticks(&mut engine, 1500);
    assert!(co2_pa_at(&engine, who) >= u64::from(first_tier));
    assert!(oxy(&engine, who) > 0, "hypercapnia: short of breath");
}

#[test]
fn too_little_oxygen_suffocates_even_at_full_pressure() {
    let (mut engine, who) = room(false);
    // Nitrogen at full pressure, oxygen at a tenth of standard.
    let mut thin = GasMix::standard();
    thin.amounts[Gas::O2.index()] = 21_000;
    thin.amounts[Gas::N2.index()] = STANDARD_AMOUNT - 21_000;
    let level = engine.base_level_mut();
    for y in 2..=7 {
        for x in 2..=7 {
            level.atmos.set_mix(x, y, thin).unwrap();
        }
    }
    ticks(&mut engine, 20);
    assert!(oxy(&engine, who) > 0, "hypoxia");
}

#[test]
fn the_generator_makes_oxygen_only_while_there_is_too_little() {
    let (mut engine, _) = room(true);
    // Empty the generator's tile of oxygen: it makes some.
    let level = engine.base_level_mut();
    let mut air = level.atmos.mix(3, 4);
    air.amounts[Gas::O2.index()] = 0;
    level.atmos.set_mix(3, 4, air).unwrap();
    let before = in_room(&engine, Gas::O2);
    // Life support works on the ticks the gases mix.
    ticks(&mut engine, crate::game::atmosphere::MIX_INTERVAL as u32);
    assert!(in_room(&engine, Gas::O2) > before);
    // Standard air has enough: at 21% it is 21 278 Pa, past 21 000.
    let def = engine.defs().tile(TileKind::OxygenGenerator).life_support;
    let Some(LifeSupport::Oxygen { up_to_pa, .. }) = def else {
        panic!("the generator makes oxygen");
    };
    assert!(GasMix::standard().partial_pa(Gas::O2) >= u64::from(up_to_pa));
}

#[test]
fn a_save_mid_breath_loads_the_same() {
    let (mut engine, _) = room(true);
    ticks(&mut engine, 37);
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    ticks(&mut engine, 200);
    ticks(&mut loaded, 200);
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
}

#[test]
fn the_generator_fills_a_room_patched_after_a_breach() {
    let (mut engine, who) = room(true);
    // Out of the way of the air: this is about the machine.
    engine.ecs.entity_mut(who).despawn();
    // The breach is patched: not a breath of air is left.
    let level = engine.base_level_mut();
    for y in 2..=7 {
        for x in 2..=7 {
            level.atmos.set_mix(x, y, GasMix::empty()).unwrap();
        }
    }
    let pressure = |engine: &GameEngine| engine.base_level().atmos.mix(3, 3).pressure_pa();
    assert_eq!(pressure(&engine), 0);
    ticks(&mut engine, 200);
    let air = engine.base_level().atmos.mix(3, 3);
    assert!(air.pressure_pa() > 0, "it fills again");
    assert_eq!(u64::from(air.amount(Gas::O2)), air.total(), "with oxygen");
    let warm = crate::game::atmosphere::ROOM_TEMPERATURE;
    assert!(
        air.temperature.abs_diff(warm) < 500,
        "near room temperature: {}",
        air.temperature
    );
    let was = pressure(&engine);
    ticks(&mut engine, 2000);
    assert!(pressure(&engine) > was, "and keeps filling");
    // Until there is enough to breathe beside it: past the medical
    // minimum, and past where an unsealed body is hurt by low pressure.
    let def = engine.defs().medical.clone();
    let mut thick = 0;
    for _ in 0..200 {
        ticks(&mut engine, 200);
        let next = engine.base_level().atmos.mix(3, 3);
        thick += 1;
        if next.partial_pa(Gas::O2) >= u64::from(def.breathing.min_oxygen_pa)
            && next.pressure_pa() >= def.vacuum.below_pa
        {
            return;
        }
    }
    panic!("never breathable after {thick} rounds");
}
