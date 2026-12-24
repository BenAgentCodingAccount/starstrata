//! The demo medbay: its machines (powered), and its stocked units
//! (`docs/design/medical.md`, decision 25).

use crate::game::engine::GameEngine;
use crate::game::equipment::{Contents, StorageUnit};
use crate::game::read;
use crate::game::world::{Item, Position, TileKind};

/// The item kinds in the unit at `at`.
fn kinds_in(engine: &GameEngine, at: Position) -> Vec<u16> {
    let unit = read::with::<StorageUnit>(&engine.ecs)
        .find(|(e, _)| e.get::<Position>() == Some(&at))
        .map(|(e, _)| e.id())
        .expect("a unit there");
    let held = engine
        .ecs
        .get::<Contents>(unit)
        .map_or(&[][..], |c| &c.0[..]);
    held.iter()
        .filter_map(|&e| engine.ecs.get::<Item>(e).map(|i| i.item_type_id))
        .collect()
}

#[test]
fn the_medbay_has_its_machines_and_they_have_power() {
    let engine = GameEngine::new_demo_scene();
    let map = engine.tile_map();
    for (x, y, kind) in [
        (99, 82, TileKind::MedicalBed),
        (101, 82, TileKind::MedicalBed),
        (100, 82, TileKind::IvStand),
        (100, 80, TileKind::Sleeper),
        (104, 80, TileKind::BodyScanner),
        (104, 84, TileKind::OperatingTable),
    ] {
        assert_eq!(map.tile(x, y), Some(kind), "({x}, {y})");
    }
    for (x, y) in [(100, 80), (104, 80)] {
        assert!(
            engine.look_at(x, y).unwrap().powered,
            "({x}, {y}) has power"
        );
    }
}

#[test]
fn the_medbay_is_stocked_and_other_levels_have_a_first_aid_kit() {
    let engine = GameEngine::new_demo_scene();
    let kits = kinds_in(&engine, Position::primary(106, 82));
    for kit in 54..=60 {
        assert_eq!(kits.iter().filter(|&&k| k == kit).count(), 2, "kit {kit}");
    }
    let bottles = kinds_in(&engine, Position::primary(106, 83));
    assert!((35..=46).all(|b| bottles.contains(&b)), "every bottle");
    assert!(bottles.contains(&34), "syringes");
    let blood = kinds_in(&engine, Position::primary(106, 84));
    assert!((62..=69).all(|b| blood.contains(&b)), "every blood type");
    assert_eq!(blood.iter().filter(|&&k| k == 62).count(), 3, "extra O-");
    assert!(blood.contains(&75), "the surgical kit");
    assert!(
        kinds_in(&engine, Position::primary(74, 79)).contains(&54),
        "galley"
    );
    let elsewhere = read::with::<StorageUnit>(&engine.ecs)
        .filter_map(|(e, _)| e.get::<Position>().copied())
        .filter(|p| (p.grid, p.z) != (Position::primary(0, 0).grid, 0))
        .filter(|&p| kinds_in(&engine, p).contains(&54))
        .count();
    assert!(
        elsewhere >= 3,
        "reactor hall, shuttle and outpost: {elsewhere}"
    );
}
