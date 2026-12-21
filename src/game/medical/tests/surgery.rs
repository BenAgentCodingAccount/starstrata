//! Tests of surgery: whole operations step by step, organs out and in,
//! failed steps, and what a held item offers.

use super::*;
use crate::game::medical::surgery::{options, SurgeryOption};
use crate::game::medical::{Operation, OperationKind, OrganDamage, SurgeryStep};
use crate::game::world::{Item, PersistId, Position, TileKind};

const SCALPEL: u16 = 70;
const HEMOSTAT: u16 = 71;
const RETRACTOR: u16 = 72;
const SAW: u16 = 73;
const CAUTERY: u16 = 74;
const EYES: u16 = 77;
const TABLE: (u16, u16) = (80, 90);

/// The demo with its first crew member lying on `surface` at `TABLE`, the
/// player beside them; the patient and their `PersistId`.
fn theatre(surface: TileKind) -> (GameEngine, Entity, u64) {
    let mut engine = GameEngine::new_demo_scene();
    // Steps go by the surface and the tool here; skill is tested apart.
    crate::game::test_support::plain_work(&mut engine);
    let mut crew: Vec<(u64, Entity)> =
        crate::game::read::with::<crate::game::test_room::Crew>(&engine.ecs)
            .map(|(e, _)| (e.get::<PersistId>().unwrap().0, e.id()))
            .collect();
    crew.sort_unstable();
    let (id, patient) = crew[0];
    engine
        .ecs
        .entity_mut(patient)
        .insert((Position::primary(TABLE.0, TABLE.1), Lying))
        .remove::<crate::game::world::Routine>();
    engine
        .tile_map_mut()
        .set_tile(TABLE.0, TABLE.1, surface)
        .expect("a corridor tile");
    move_player(&mut engine, (TABLE.0 + 1, TABLE.1));
    (engine, patient, id)
}

/// One step with a new `tool` in the active hand.
fn step(engine: &mut GameEngine, tool: u16, patient: u64, start: Option<(OperationKind, Organ)>) {
    wear(engine, EquipSlot::LeftHand, tool);
    engine.enqueue(PlayerCommand::Operate { patient, start });
    engine.tick();
}

#[test]
fn repairing_the_heart_on_a_table_takes_every_step_and_mends_it() {
    let (mut engine, patient, id) = theatre(TileKind::OperatingTable);
    let mut body = body_of(&engine, patient);
    body.organs[Organ::Heart.index()] = 2000;
    engine.ecs.entity_mut(patient).insert(body);
    step(
        &mut engine,
        SCALPEL,
        id,
        Some((OperationKind::Repair, Organ::Heart)),
    );
    let open = engine.ecs.get::<Operation>(patient).copied();
    assert_eq!(open.map(|o| o.done), Some(1), "cut");
    for tool in [HEMOSTAT, RETRACTOR, SAW, HEMOSTAT] {
        step(&mut engine, tool, id, None);
    }
    assert_eq!(body_of(&engine, patient).organ(Organ::Heart), 0, "mended");
    assert!(engine.ecs.get::<Operation>(patient).is_some(), "still open");
    step(&mut engine, CAUTERY, id, None);
    assert!(engine.ecs.get::<Operation>(patient).is_none(), "closed");
}

#[test]
fn eyes_come_out_as_an_item_and_go_back_in() {
    let (mut engine, patient, id) = theatre(TileKind::OperatingTable);
    let mut body = body_of(&engine, patient);
    body.organs[Organ::Eyes.index()] = 120;
    engine.ecs.entity_mut(patient).insert(body);
    step(
        &mut engine,
        SCALPEL,
        id,
        Some((OperationKind::Remove, Organ::Eyes)),
    );
    // No saw for the eyes: clamp, open, take out, close.
    for tool in [HEMOSTAT, RETRACTOR, HEMOSTAT, CAUTERY] {
        step(&mut engine, tool, id, None);
    }
    assert!(body_of(&engine, patient).missing[Organ::Eyes.index()]);
    assert!(engine.ecs.get::<Operation>(patient).is_none());
    let at = Position::primary(TABLE.0, TABLE.1);
    let (eyes, damage) = crate::game::read::with::<Item>(&engine.ecs)
        .find(|(e, i)| i.item_type_id == EYES && e.get::<Position>() == Some(&at))
        .map(|(e, _)| (e.id(), e.get::<OrganDamage>().copied()))
        .expect("the eyes lie by the table");
    assert_eq!(damage, Some(OrganDamage(120)));
    // Back in: the eyes are held for the implant step.
    engine.ecs.entity_mut(eyes).remove::<Position>();
    step(
        &mut engine,
        SCALPEL,
        id,
        Some((OperationKind::Insert, Organ::Eyes)),
    );
    for tool in [HEMOSTAT, RETRACTOR] {
        step(&mut engine, tool, id, None);
    }
    let player = engine.player().unwrap();
    let mut equipment = engine.ecs.get::<Equipment>(player).cloned().unwrap();
    equipment.set(EquipSlot::LeftHand, Some(eyes));
    engine.ecs.entity_mut(player).insert(equipment);
    engine.enqueue(PlayerCommand::Operate {
        patient: id,
        start: None,
    });
    engine.tick();
    let body = body_of(&engine, patient);
    assert!(!body.missing[Organ::Eyes.index()]);
    assert_eq!(body.organ(Organ::Eyes), 120, "the eyes keep their damage");
    assert!(engine.ecs.get_entity(eyes).is_none(), "used up");
}

#[test]
fn on_the_floor_some_steps_fail_and_hurt_the_part() {
    let (mut engine, patient, id) = theatre(TileKind::Floor);
    let mut failed = false;
    for _ in 0..30 {
        let before = body_of(&engine, patient).parts[BodyPart::Head.index()].brute;
        let open = engine.ecs.get::<Operation>(patient).copied();
        let start = open
            .is_none()
            .then_some((OperationKind::Remove, Organ::Eyes));
        step(&mut engine, SCALPEL, id, start);
        let after = body_of(&engine, patient).parts[BodyPart::Head.index()].brute;
        if engine.ecs.get::<Operation>(patient).map(|o| o.done) == Some(0) {
            assert!(after > before, "a failed cut hurts the head");
            failed = true;
            break;
        }
        engine.ecs.entity_mut(patient).remove::<Operation>();
    }
    assert!(failed, "at 50% one of 30 cuts fails");
}

#[test]
fn a_held_item_offers_what_it_can_do() {
    let defs = Defs::builtin();
    let item = |kind| defs.new_item(kind, 1);
    let mut body = Body::default();
    body.organs[Organ::Liver.index()] = 50;
    let scalpel = options(defs, Some(&item(SCALPEL)), &body, None);
    let repair = SurgeryOption {
        start: Some((OperationKind::Repair, Organ::Liver)),
        step: SurgeryStep::Incise,
    };
    assert_eq!(scalpel.first(), Some(&repair));
    assert_eq!(
        scalpel.len(),
        1 + Organ::COUNT,
        "repair the liver, or take any out"
    );
    assert!(options(defs, Some(&item(HEMOSTAT)), &body, None).is_empty());
    let open = Operation {
        kind: OperationKind::Repair,
        organ: Organ::Liver,
        done: 1,
    };
    let clamp = options(defs, Some(&item(HEMOSTAT)), &body, Some(open));
    assert_eq!(clamp.first().map(|o| o.step), Some(SurgeryStep::Clamp));
    let close = options(defs, Some(&item(CAUTERY)), &body, Some(open));
    assert_eq!(
        close.first().map(|o| o.step),
        Some(SurgeryStep::Cauterize),
        "closes early"
    );
    assert!(options(defs, Some(&item(SAW)), &body, Some(open)).is_empty());
}
