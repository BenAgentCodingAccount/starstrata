use super::*;
use crate::game::defs::CraftStat;
use crate::game::GameEngine;

const STEEL: u16 = 4;
const TITANIUM: u16 = 99;
const PLASTIC: u16 = 117;
const CHASSIS: u16 = 146;
const BIN: u16 = 145;

fn of(item: u16, count: u16) -> Feedstock {
    Feedstock {
        item,
        variant: None,
        count,
    }
}

#[test]
fn the_same_made_again_is_the_same_thing() {
    let mut engine = GameEngine::new_with_test_room();
    let world = &mut engine.ecs;
    let first = make(world, CHASSIS, &[of(STEEL, 4)], 3).unwrap();
    assert_eq!(make(world, CHASSIS, &[of(STEEL, 4)], 3), Some(first));
    // Brought in two loads, it is still four sheets.
    let loads = [of(STEEL, 1), of(STEEL, 3)];
    assert_eq!(make(world, CHASSIS, &loads, 3), Some(first));
    assert_ne!(make(world, CHASSIS, &[of(STEEL, 4)], 4), Some(first));
    assert_ne!(make(world, CHASSIS, &[of(TITANIUM, 4)], 3), Some(first));
    assert_eq!(world.resource::<ItemVariants>().len(), 3);
    // A wrench is a wrench.
    assert_eq!(make(world, 1, &[of(STEEL, 1)], 3), None);
}

#[test]
fn each_material_is_good_for_something() {
    let defs = Defs::builtin();
    let made = |item, from: &[Feedstock], stat| {
        let record = derive(defs, &ItemVariants::default(), item, from, 5).unwrap();
        record.stat(stat).unwrap()
    };
    let chassis = |of_what, stat| made(CHASSIS, &[of(of_what, 4)], stat);
    let light = CraftStat::Lightness;
    let heat = CraftStat::HeatTolerance;
    assert!(chassis(TITANIUM, light) > chassis(STEEL, light));
    assert!(chassis(100, heat) > chassis(TITANIUM, heat));
    let bin = |most, rest, stat| made(BIN, &[of(most, 3), of(rest, 1)], stat);
    let (room, strong) = (CraftStat::Capacity, CraftStat::Integrity);
    assert!(bin(PLASTIC, STEEL, room) > bin(STEEL, PLASTIC, room));
    assert!(bin(PLASTIC, STEEL, strong) < bin(STEEL, PLASTIC, strong));
}

#[test]
fn a_mineral_of_its_own_carries_into_what_is_made_of_it() {
    let mut engine = GameEngine::new_with_test_room();
    let world = &mut engine.ecs;
    let plain = make(world, CHASSIS, &[of(STEEL, 4)], 3);
    let mut props = Defs::builtin().crafting.material(STEEL).unwrap().props;
    props.hardness = 95;
    let hard = VariantRecord::mineral(STEEL, props);
    let hard = world.resource_mut::<ItemVariants>().intern(hard);
    let from = Feedstock {
        variant: Some(hard),
        ..of(STEEL, 4)
    };
    let better = make(world, CHASSIS, &[from], 3);
    let integrity = |id: Option<VariantId>| {
        let record = world.resource::<ItemVariants>().get(id.unwrap()).unwrap();
        record.stat(CraftStat::Integrity).unwrap()
    };
    assert!(integrity(better) > integrity(plain) + 100);
}

#[test]
fn a_thing_is_named_for_what_it_is_mostly_made_of() {
    let mut engine = GameEngine::new_with_test_room();
    let made = make(&mut engine.ecs, CHASSIS, &[of(TITANIUM, 4)], 3);
    let mut item = engine.defs().new_item(CHASSIS, 1);
    assert_eq!(name_of(&engine.ecs, item), "Chassis");
    item.variant = made;
    assert_eq!(name_of(&engine.ecs, item), "Titanium Chassis");
}
