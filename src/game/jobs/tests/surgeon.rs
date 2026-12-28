//! Operations, blood and organ medicines, by the crew.

use super::care::{at, body, hurt, supply, ward, BED};
use super::*;
use crate::game::medical::{is_lying, Body, DamageKind, IvLine, Operation, Organ, OrganDamage};
use crate::game::medical::{BloodType, BodyPart};

pub(super) const SURGICAL_KIT: u16 = 75;
const BRUTE_KIT: u16 = 55;
const HEART: u16 = 78;
const SYRINGE: u16 = 34;
const PERIDAXON_BOTTLE: u16 = 46;
const BLOOD_A_POS: u16 = 65;
const BLOOD_O_NEG: u16 = 62;
pub(super) const TABLE: (u16, u16) = (4, 5);
const STAND: (u16, u16) = (7, 6);

pub(super) fn furnish(engine: &mut GameEngine) {
    let map = &mut engine.base_level_mut().tile_map;
    map.set_tile(TABLE.0, TABLE.1, TileKind::OperatingTable)
        .unwrap();
    map.set_tile(STAND.0, STAND.1, TileKind::IvStand).unwrap();
}

pub(super) fn kit(engine: &mut GameEngine, kind: u16) {
    let kit = supply(engine, kind, 1);
    crate::game::equipment::kit::fill_kit(&mut engine.ecs, kit);
}

fn harm(engine: &mut GameEngine, who: Entity, organ: Organ, damage: u32) {
    let mut body = engine.ecs.get_mut::<Body>(who).unwrap();
    body.organs[organ.index()] = damage;
}

#[test]
fn a_failing_organ_is_operated_on_at_the_operating_table() {
    let (mut engine, who, _) = ward(&[5]);
    furnish(&mut engine);
    kit(&mut engine, SURGICAL_KIT);
    harm(&mut engine, who, Organ::Liver, 7000);
    let open = |e: &mut GameEngine| e.ecs.get::<Operation>(who).is_some();
    assert!(until(&mut engine, 400, open));
    assert_eq!(at(&engine, who), TABLE);
    let mended = |e: &mut GameEngine| body(e, who).organ(Organ::Liver) == 0;
    assert!(until(&mut engine, 600, mended));
    let up = |e: &mut GameEngine| e.ecs.get::<Operation>(who).is_none() && !is_lying(&e.ecs, who);
    assert!(until(&mut engine, 600, up), "closed, and up again");
}

#[test]
fn someone_without_a_heart_gets_the_one_in_stock() {
    let (mut engine, who, _) = ward(&[5]);
    furnish(&mut engine);
    kit(&mut engine, SURGICAL_KIT);
    let heart = supply(&mut engine, HEART, 1);
    engine.ecs.entity_mut(heart).insert(OrganDamage(500));
    let def = engine.defs().medical.clone();
    let mut patient = engine.ecs.get_mut::<Body>(who).unwrap();
    patient.take_out(&def, Organ::Heart);
    let drug = crate::game::medical::Reagent::Epinephrine;
    patient.reagents.add(drug, 1900);
    let has_one = |e: &mut GameEngine| !body(e, who).is_missing(Organ::Heart);
    assert!(until(&mut engine, 900, has_one));
    assert_eq!(body(&engine, who).organ(Organ::Heart), 500);
}

#[test]
fn a_hurt_organ_gets_its_medicine_by_syringe() {
    let (mut engine, who, _) = ward(&[1]);
    supply(&mut engine, SYRINGE, 1);
    supply(&mut engine, PERIDAXON_BOTTLE, 1);
    harm(&mut engine, who, Organ::Stomach, 2000);
    let better = |e: &mut GameEngine| body(e, who).organ(Organ::Stomach) < 1000;
    assert!(until(&mut engine, 900, better));
    assert_eq!(body(&engine, who).toxin, 0, "never too much of it");
}

#[test]
fn the_pale_get_blood_of_a_kind_they_can_take() {
    let (mut engine, who, _) = ward(&[1]);
    furnish(&mut engine);
    supply(&mut engine, BLOOD_A_POS, 1);
    supply(&mut engine, BLOOD_O_NEG, 1);
    let mut patient = engine.ecs.get_mut::<Body>(who).unwrap();
    patient.blood_type = BloodType::BNeg;
    patient.blood_lost = 15_000;
    let hooked = |e: &mut GameEngine| e.ecs.get::<IvLine>(who).is_some();
    assert!(until(&mut engine, 400, hooked));
    assert_eq!(at(&engine, who), BED);
    let up = |e: &mut GameEngine| !is_lying(&e.ecs, who);
    assert!(until(&mut engine, 600, up));
    let body = body(&engine, who);
    assert_eq!((body.blood_lost, body.foreign_blood), (0, 0));
}

#[test]
fn what_is_in_a_medkit_is_used() {
    let (mut engine, who, _) = ward(&[1]);
    kit(&mut engine, BRUTE_KIT);
    hurt(&mut engine, who, DamageKind::Brute, BodyPart::Chest, 3400);
    let better = |e: &mut GameEngine| body(e, who).part(BodyPart::Chest).brute < 1500;
    assert!(until(&mut engine, 600, better));
}

#[test]
fn an_operation_goes_on_after_a_save() {
    let (mut engine, who, _) = ward(&[3]);
    furnish(&mut engine);
    kit(&mut engine, SURGICAL_KIT);
    harm(&mut engine, who, Organ::Lungs, 7000);
    let open = |e: &mut GameEngine| e.ecs.get::<Operation>(who).is_some();
    assert!(until(&mut engine, 400, open));
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    for _ in 0..400 {
        engine.tick();
        loaded.tick();
    }
    assert_eq!(engine.canonical_hash(), loaded.canonical_hash());
}
