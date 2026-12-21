//! Tests of IV drips: hanging a bag, hooking a patient up, the drip, and
//! the line coming out.

use super::*;
use crate::game::world::{PersistId, Position, TileKind};

const BLOOD_BAG_O_NEG: u16 = 62;
const DEXALIN_BOTTLE: u16 = 38;
/// A corridor tile for the patient, the stand below them, the player east.
const BED: (u16, u16) = (80, 90);
const STAND: (u16, u16) = (80, 91);
const PLAYER: (u16, u16) = (81, 90);

/// The demo with its first crew member lying still at `BED`, an IV stand
/// at `STAND` and the player at `PLAYER`; their entity and `PersistId`.
fn ward() -> (GameEngine, Entity, u64) {
    let mut engine = GameEngine::new_demo_scene();
    let mut crew: Vec<(u64, Entity)> =
        crate::game::read::with::<crate::game::test_room::Crew>(&engine.ecs)
            .map(|(e, _)| (e.get::<PersistId>().unwrap().0, e.id()))
            .collect();
    crew.sort_unstable();
    let (id, patient) = crew[0];
    engine
        .ecs
        .entity_mut(patient)
        .insert((Position::primary(BED.0, BED.1), Lying))
        .remove::<crate::game::world::Routine>();
    engine
        .tile_map_mut()
        .set_tile(STAND.0, STAND.1, TileKind::IvStand)
        .expect("a corridor tile");
    move_player(&mut engine, PLAYER);
    (engine, patient, id)
}

/// A new item of `kind` lying on the stand.
fn hang_new(engine: &mut GameEngine, kind: u16) -> Entity {
    let item = engine.defs().new_item(kind, 1);
    engine.spawn_with_id((Position::primary(STAND.0, STAND.1), item))
}

fn hook(engine: &mut GameEngine, patient: u64, hook: bool) {
    engine.enqueue(PlayerCommand::HookIv { patient, hook });
    engine.tick();
}

#[test]
fn a_hung_blood_bag_drips_into_a_hooked_up_patient() {
    let (mut engine, patient, id) = ward();
    let bag = hang_new(&mut engine, BLOOD_BAG_O_NEG);
    let mut body = body_of(&engine, patient);
    body.blood_lost = 10000;
    engine.ecs.entity_mut(patient).insert(body);
    hook(&mut engine, id, true);
    assert!(engine.ecs.get::<IvLine>(patient).is_some());
    let per_tick = def().iv.blood_per_tick;
    ticks(&mut engine, 10);
    let left = engine.ecs.get::<BloodLeft>(bag).unwrap().0;
    assert!(left < 20000 && left >= 20000 - 11 * per_tick, "{left}");
    assert!(body_of(&engine, patient).blood_lost < 10000);
    assert_eq!(
        body_of(&engine, patient).foreign_blood,
        0,
        "O- gives to anyone"
    );
    hook(&mut engine, id, false);
    assert!(engine.ecs.get::<IvLine>(patient).is_none());
}

#[test]
fn a_hung_bottle_drips_its_reagents() {
    let (mut engine, patient, id) = ward();
    hang_new(&mut engine, DEXALIN_BOTTLE);
    hook(&mut engine, id, true);
    ticks(&mut engine, 3);
    let body = body_of(&engine, patient);
    assert!(body.reagents.get(Reagent::Dexalin) > 0);
}

#[test]
fn nobody_is_hooked_up_standing_or_with_nothing_hung() {
    let (mut engine, patient, id) = ward();
    hook(&mut engine, id, true);
    assert!(engine.ecs.get::<IvLine>(patient).is_none(), "nothing hung");
    hang_new(&mut engine, BLOOD_BAG_O_NEG);
    engine.ecs.entity_mut(patient).remove::<Lying>();
    hook(&mut engine, id, true);
    assert!(engine.ecs.get::<IvLine>(patient).is_none(), "standing");
}

#[test]
fn the_line_comes_out_when_the_patient_gets_up_or_the_bag_is_taken() {
    let (mut engine, patient, id) = ward();
    let bag = hang_new(&mut engine, BLOOD_BAG_O_NEG);
    hook(&mut engine, id, true);
    engine.ecs.entity_mut(patient).remove::<Lying>();
    engine.tick();
    assert!(engine.ecs.get::<IvLine>(patient).is_none());
    engine.ecs.entity_mut(patient).insert(Lying);
    hook(&mut engine, id, true);
    engine.ecs.entity_mut(bag).remove::<Position>();
    engine.tick();
    assert!(engine.ecs.get::<IvLine>(patient).is_none());
}

#[test]
fn a_carried_bag_hangs_on_a_stand_within_reach() {
    let (mut engine, _, _) = ward();
    let bag = wear(&mut engine, EquipSlot::LeftHand, BLOOD_BAG_O_NEG);
    let id = engine.ecs.get::<PersistId>(bag).unwrap().0;
    engine.enqueue(PlayerCommand::HangIv {
        item: id,
        dx: -1,
        dy: 1,
    });
    engine.tick();
    assert_eq!(
        engine.ecs.get::<Position>(bag),
        Some(&Position::primary(STAND.0, STAND.1))
    );
    let look = engine.look_at(BED.0, BED.1).unwrap();
    assert_eq!(look.iv, Some(false), "ready to hook up");
}

#[test]
fn the_dead_get_no_drip() {
    let (mut engine, patient, id) = ward();
    let bag = hang_new(&mut engine, BLOOD_BAG_O_NEG);
    let mut body = body_of(&engine, patient);
    body.dead = true;
    engine.ecs.entity_mut(patient).insert(body);
    hook(&mut engine, id, true);
    assert!(engine.ecs.get::<IvLine>(patient).is_none(), "not hooked up");
    // A line put in before they died comes out without a drop.
    let bag_id = engine.ecs.get::<PersistId>(bag).unwrap().0;
    engine.ecs.entity_mut(patient).insert(IvLine {
        stand: Position::primary(STAND.0, STAND.1),
        bag: bag_id,
    });
    ticks(&mut engine, 3);
    assert!(engine.ecs.get::<IvLine>(patient).is_none());
    assert_eq!(engine.ecs.get::<BloodLeft>(bag).map(|b| b.0), None);
}
