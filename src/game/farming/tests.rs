//! Tests of crops: growing, what is bad for them, and what people do.

use super::*;
use crate::game::GameEngine;

/// A tray of the demo station's: potatoes.
const TRAY: (u16, u16) = (65, 81);

fn at(tray: (u16, u16)) -> Position {
    Position::primary(tray.0, tray.1)
}

fn set(engine: &mut GameEngine, tray: Tray) {
    engine.base_level_mut().trays.insert(TRAY, tray);
}

fn seen(engine: &GameEngine) -> Tray {
    engine.base_level().trays[&TRAY].clone()
}

/// A tray with a plant of the crop 1, `permille` of the way.
fn with_plant(engine: &GameEngine, permille: u32) -> Tray {
    let def = &engine.defs().crops;
    Tray {
        sow: Some(1),
        plant: grown(def, 1, permille),
        water: def.tray.holds_ml,
        done: 0,
    }
}

/// The demo with nobody to do anything unasked.
fn alone() -> GameEngine {
    let mut engine = GameEngine::new_demo_scene();
    engine.base_level_mut().trays.clear();
    engine
}

fn items(engine: &GameEngine, kind: u16) -> u32 {
    let all = crate::game::read::with::<crate::game::world::Item>(&engine.ecs);
    let own = all.filter(|(_, s)| s.item_type_id == kind);
    own.map(|(_, s)| u32::from(s.stack_count)).sum()
}

#[test]
fn a_watered_lit_tray_grows_without_ailing() {
    let mut engine = alone();
    let tray = with_plant(&engine, 100);
    set(&mut engine, tray.clone());
    for _ in 0..1000 {
        engine.tick();
    }
    let plant = seen(&engine).plant.unwrap();
    assert_eq!(plant.health, FULL_HEALTH, "{:?}", plant.strains);
    assert_eq!(plant.strains, []);
    // A hundred seconds at a full pace.
    assert_eq!(plant.grown, tray.plant.unwrap().grown + 100 * 100);
    let def = &engine.defs().crops.tray;
    assert!(seen(&engine).water + def.drinks_ml >= def.holds_ml, "piped");
}

/// One step of growing for `tray` alone, away from the station's pipes.
fn step_with(engine: &mut GameEngine, change: impl Fn(&mut Level, &mut Tray)) -> Plant {
    let def = engine.defs().crops.clone();
    let mut tray = with_plant(engine, 500);
    let level = engine.base_level_mut();
    change(level, &mut tray);
    growth::step(&def, level, TRAY, &mut tray);
    tray.plant.unwrap()
}

#[test]
fn each_thing_wrong_is_noticed_and_costs_health() {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    let rules = engine.defs().crops.tray.clone();
    let before = with_plant(&engine, 500).plant.unwrap().grown;
    let dry = step_with(&mut engine, |_, t| t.water = 0);
    assert_eq!(dry.strains, [Strain::Dry]);
    assert_eq!(dry.grown, before, "it stops growing");
    let untended = step_with(&mut engine, |_, t| {
        t.plant.as_mut().unwrap().untended = rules.neglected_s;
    });
    assert_eq!(untended.strains, [Strain::Untended]);
    assert!(untended.grown > before, "it still grows");
    let dark = step_with(&mut engine, |l, _| l.power.powered.clear());
    assert_eq!(dark.strains, [Strain::Dark]);
    for plant in [dry, untended, dark] {
        let cost = engine.defs().crops.cost(plant.strains[0]);
        assert!(cost > 0);
        assert_eq!(u32::from(plant.health), u32::from(FULL_HEALTH) - cost);
    }
}

#[test]
fn a_plant_nobody_waters_dies_and_gives_less_the_worse_it_is() {
    let engine = GameEngine::new_demo_scene();
    let def = &engine.defs().crops;
    let crop = def.crop(1).unwrap();
    let mut plant = grown(def, 1, 1000).unwrap();
    assert_eq!(plant.growth(crop), Growth::Ripe);
    assert_eq!(plant.gives(crop), crop.gives);
    plant.health = 100;
    assert_eq!(plant.gives(crop), 1);
    plant.health = 0;
    assert_eq!(plant.growth(crop), Growth::Dead);
    let tray = Tray {
        plant: Some(plant),
        ..Tray::default()
    };
    assert_eq!(chore(def, &tray), Some(Chore::Clear));
}

#[test]
fn crew_pick_what_is_ripe_and_plant_the_next() {
    let mut engine = alone();
    let mut tray = with_plant(&engine, 1000);
    tray.sow = Some(4);
    set(&mut engine, tray);
    let before = items(&engine, 118);
    let mut n = 0;
    while seen(&engine).plant.as_ref().is_none_or(|p| p.crop != 4) {
        engine.tick();
        n += 1;
        assert!(n < 1500, "{:?}", seen(&engine));
    }
    let gives = u32::from(engine.defs().crops.crop(1).unwrap().gives);
    assert_eq!(items(&engine, 118), before + gives);
    let said = engine
        .activity()
        .entries
        .iter()
        .any(|e| e.text.contains("picked 3 Potato"));
    assert!(said, "it is in the log");
}

#[test]
fn a_tray_is_told_what_to_grow_and_the_row_with_it() {
    let mut engine = alone();
    engine.sow(at(TRAY), Some(3));
    engine.sow_beside(at(TRAY));
    let level = engine.base_level();
    let sown: Vec<_> = level.trays.iter().map(|(p, t)| (p.1, t.sow)).collect();
    assert_eq!(sown, [(81, Some(3)); 7], "its row, no other");
    engine.sow(at(TRAY), Some(999));
    assert_eq!(engine.base_level().trays.len(), 6);
}
