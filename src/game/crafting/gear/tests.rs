//! Tests of what guns and gear come out as.

use super::*;
use crate::game::crafting::{make, name_of, variant_of};
use crate::game::defs::CraftStat;
use crate::game::GameEngine;

const STEEL: u16 = 4;
const TITANIUM: u16 = 99;
const ALLOY: u16 = 100;
const FLUX: u16 = 101;
const PLASTIC: u16 = 117;
const VEST: u16 = 8;
const PISTOL: u16 = 85;
const CELL: u16 = 89;
const SHOTGUN: u16 = 108;
const BOARD: u16 = 140;
const CAPACITOR: u16 = 141;
const MANIPULATOR: u16 = 142;
const EMITTER: u16 = 144;
const BIN: u16 = 145;
const CHASSIS: u16 = 146;

fn of(item: u16, count: u16) -> Feedstock {
    Feedstock {
        item,
        variant: None,
        count,
    }
}

/// A component `item` made by someone at `level`.
fn part(engine: &mut GameEngine, item: u16, from: &[Feedstock], level: u8) -> Feedstock {
    let variant = make(&mut engine.ecs, item, from, level);
    assert!(variant.is_some());
    Feedstock {
        variant,
        ..of(item, 1)
    }
}

/// What each stat of `item` made so comes to.
fn outcome(engine: &mut GameEngine, item: u16, from: &[Feedstock], level: u8) -> StatOverrides {
    let made = make(&mut engine.ecs, item, from, level).unwrap();
    let all = engine.ecs.resource::<ItemVariants>();
    all.get(made).unwrap().sets.clone()
}

fn get(sets: &StatOverrides, stat: Stat) -> u32 {
    StatOverrides::mult(Some(sets), stat)
}

#[test]
fn a_gun_is_as_good_as_its_parts_and_named_for_its_chassis() {
    let mut engine = GameEngine::new_with_test_room();
    let e = &mut engine;
    let arm = part(e, MANIPULATOR, &[of(STEEL, 2), of(5, 1)], 4);
    let steel = part(e, CHASSIS, &[of(STEEL, 4)], 4);
    let titanium = part(e, CHASSIS, &[of(TITANIUM, 4)], 4);
    let plain = outcome(e, PISTOL, &[steel, arm], 4);
    // An ordinary one by ordinary hands is much like one that is bought.
    for stat in [Stat::Damage, Stat::SpreadMult, Stat::Mass] {
        let by = get(&plain, stat);
        assert!((880..=1150).contains(&by), "{stat:?} {by}");
    }
    let light = outcome(e, PISTOL, &[titanium, arm], 4);
    assert!(get(&light, Stat::Mass) < get(&plain, Stat::Mass));
    let master = outcome(e, PISTOL, &[steel, arm], 10);
    assert!(get(&master, Stat::Damage) > get(&plain, Stat::Damage));
    assert!(get(&master, Stat::SpreadMult) < get(&plain, Stat::SpreadMult));

    let mut gun = e.defs().new_item(PISTOL, 1);
    gun.variant = make(&mut e.ecs, PISTOL, &[titanium, arm], 4);
    assert_eq!(name_of(&e.ecs, gun), "Titanium Pistol");
    // Bought parts say nothing of how good they are.
    let bought = [of(CHASSIS, 1), of(MANIPULATOR, 1)];
    assert_eq!(make(&mut e.ecs, PISTOL, &bought, 10), None);
}

#[test]
fn each_guns_own_part_counts() {
    let mut engine = GameEngine::new_with_test_room();
    let e = &mut engine;
    let chassis = part(e, CHASSIS, &[of(STEEL, 4)], 5);
    let board = part(e, BOARD, &[of(ALLOY, 2), of(PLASTIC, 1)], 5);
    let weak = part(e, EMITTER, &[of(ALLOY, 2), of(FLUX, 1)], 5);
    let strong = part(e, EMITTER, &[of(FLUX, 2), of(TITANIUM, 1)], 5);
    let laser = |e: &mut GameEngine, emitter| outcome(e, 107, &[chassis, emitter, board], 5);
    let (weak, strong) = (laser(e, weak), laser(e, strong));
    assert!(get(&strong, Stat::Damage) > get(&weak, Stat::Damage));
    assert!(get(&strong, Stat::SpreadMult) > get(&weak, Stat::SpreadMult));

    let arm = part(e, MANIPULATOR, &[of(STEEL, 2), of(5, 1)], 5);
    let small = part(e, BIN, &[of(STEEL, 3), of(PLASTIC, 1)], 5);
    let large = part(e, BIN, &[of(PLASTIC, 3), of(STEEL, 1)], 5);
    let shotgun = |e: &mut GameEngine, bin| outcome(e, SHOTGUN, &[chassis, arm, bin], 5);
    let (small, large) = (shotgun(e, small), shotgun(e, large));
    assert!(get(&large, Stat::AmmoCap) > get(&small, Stat::AmmoCap));
}

#[test]
fn armour_goes_by_its_plates_and_a_battery_cell_is_plain() {
    let mut engine = GameEngine::new_with_test_room();
    let e = &mut engine;
    let vest =
        |e: &mut GameEngine, plate, level| outcome(e, VEST, &[of(PLASTIC, 2), of(plate, 4)], level);
    let (steel, titanium) = (vest(e, STEEL, 4), vest(e, TITANIUM, 4));
    assert!(get(&titanium, Stat::Mass) < get(&steel, Stat::Mass));
    for sets in [&steel, &titanium] {
        assert!((900..=1150).contains(&get(sets, Stat::Integrity)));
    }
    let best = vest(e, TITANIUM, 10);
    assert!(get(&best, Stat::Integrity) > get(&titanium, Stat::Integrity));

    assert_eq!(make(&mut e.ecs, CELL, &[of(3, 1), of(FLUX, 1)], 9), None);
    let flux = part(e, CAPACITOR, &[of(FLUX, 2), of(ALLOY, 1)], 5);
    let made = make(&mut e.ecs, CELL, &[flux, of(PLASTIC, 1)], 5);
    let mut cell = e.defs().new_item(CELL, 1);
    cell.variant = made;
    let record = variant_of(&e.ecs, cell).unwrap();
    assert_eq!(name_of(&e.ecs, cell), "Flux Weapon Cell");
    assert!(get(&record.sets, Stat::AmmoCap) > PLAIN);
    assert_eq!(record.stat(CraftStat::Capacity), None);
}
