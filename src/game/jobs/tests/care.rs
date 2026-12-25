//! The hurt lie down and are treated, the collapsed are brought to a bed.

use super::*;
use crate::game::medical::{is_downed, is_lying, Body, BodyPart, DamageKind};
use crate::game::skills::Skills;

const BRUISE_PACK: u16 = 49;
const GAUZE: u16 = 53;
const EPINEPHRINE: u16 = 47;
const BICARIDINE: u16 = 29;
const RATION: u16 = 2;
pub(super) const BED: (u16, u16) = (6, 6);

pub(super) fn body(engine: &GameEngine, who: Entity) -> &Body {
    engine.ecs.get::<Body>(who).unwrap()
}

pub(super) fn hurt(
    engine: &mut GameEngine,
    who: Entity,
    kind: DamageKind,
    part: BodyPart,
    amount: u32,
) {
    let def = engine.defs().medical.clone();
    let mut body = engine.ecs.get_mut::<Body>(who).unwrap();
    body.hurt(&def, kind, Some(part), amount);
}

fn bleed(engine: &mut GameEngine, who: Entity, rate: u32) {
    let mut body = engine.ecs.get_mut::<Body>(who).unwrap();
    body.bleeding[BodyPart::LeftArm.index()] = rate;
}

/// At death's door: every breath makes it worse.
fn collapse(engine: &mut GameEngine, who: Entity) {
    for part in [BodyPart::Head, BodyPart::Chest] {
        hurt(engine, who, DamageKind::Brute, part, 5500);
    }
    assert!(is_downed(&engine.ecs, who));
}

pub(super) fn at(engine: &GameEngine, who: Entity) -> (u16, u16) {
    engine.ecs.get::<Position>(who).unwrap().xy()
}

/// [`room`] with a medical bed in it, the patient at (2, 2), and one at
/// (8, 2) for each of `levels` of Medicine, below one another.
pub(super) fn ward(levels: &[u8]) -> (GameEngine, Entity, Vec<Entity>) {
    let (mut engine, patient) = room();
    let map = &mut engine.base_level_mut().tile_map;
    // The test room's own.
    map.set_tile(4, 2, TileKind::Floor).unwrap();
    map.set_tile(BED.0, BED.1, TileKind::MedicalBed).unwrap();
    let carers = (2u16..).zip(levels).map(|(y, &level)| {
        let who = worker(&mut engine, 8, y);
        let skills = Skills([level; crate::game::defs::SKILL_COUNT]);
        engine.ecs.entity_mut(who).insert(skills);
        who
    });
    let carers = carers.collect();
    engine.tick();
    (engine, patient, carers)
}

pub(super) fn supply(engine: &mut GameEngine, kind: u16, count: u16) -> Entity {
    let item = engine.defs().new_item(kind, count);
    engine.spawn_with_id((Position::primary(3, 7), item))
}

#[test]
fn the_hurt_lie_in_bed_until_the_best_medic_has_seen_to_them() {
    let (mut engine, who, carers) = ward(&[1, 5]);
    supply(&mut engine, BRUISE_PACK, 6);
    hurt(&mut engine, who, DamageKind::Brute, BodyPart::Chest, 3400);
    let mut carer = None;
    let better = until(&mut engine, 600, |e| {
        let treats =
            |&&c: &&Entity| matches!(job(e, c), Some(j) if matches!(j.job, JobKind::Treat { .. }));
        carer = carer.or(carers.iter().find(treats).copied());
        body(e, who).part(BodyPart::Chest).brute < 1500
    });
    assert!(better, "{:?}", body(&engine, who).part(BodyPart::Chest));
    assert_eq!(at(&engine, who), BED);
    assert_eq!(carer, Some(carers[1]));
    let up = until(&mut engine, 60, |e| !is_lying(&e.ecs, who));
    assert!(up, "up again once there is nothing more to do");
    assert_eq!(job(&engine, carers[1]), None);
}

#[test]
fn the_collapsed_are_kept_alive_where_they_lie_and_then_brought_to_a_bed() {
    let (mut engine, who, carers) = ward(&[3]);
    supply(&mut engine, EPINEPHRINE, 1);
    supply(&mut engine, GAUZE, 5);
    supply(&mut engine, BRUISE_PACK, 6);
    collapse(&mut engine, who);
    bleed(&mut engine, who, 50);
    let still = until(&mut engine, 400, |e| !body(e, who).is_bleeding());
    assert!(still && at(&engine, who) == (2, 2), "on the spot");
    assert!(body(&engine, who).reagents.0.iter().any(|&r| r > 0));
    assert!(until(&mut engine, 300, |e| at(e, who) == BED), "carried");
    assert!(is_downed(&engine.ecs, who));
    engine.tick();
    assert!(engine
        .ecs
        .get::<crate::game::pull::Pulling>(carers[0])
        .is_none());
    assert!(
        until(&mut engine, 900, |e| !is_downed(&e.ecs, who)),
        "comes to"
    );
    assert!(!body(&engine, who).dead);
}

#[test]
fn with_the_medic_down_the_next_best_steps_in() {
    let (mut engine, _, carers) = ward(&[1, 5, 2]);
    supply(&mut engine, EPINEPHRINE, 1);
    collapse(&mut engine, carers[1]);
    let seen_to = until(
        &mut engine,
        300,
        |e| matches!(job(e, carers[2]), Some(j) if matches!(j.job, JobKind::Treat { .. })),
    );
    assert!(seen_to);
    let stable = |e: &mut GameEngine| body(e, carers[1]).reagents.0.iter().any(|&r| r > 0);
    assert!(until(&mut engine, 300, stable));
}

#[test]
fn alone_they_dress_their_own_wounds() {
    let (mut engine, who, _) = ward(&[]);
    supply(&mut engine, GAUZE, 1);
    bleed(&mut engine, who, 50);
    assert!(until(&mut engine, 400, |e| !body(e, who).is_bleeding()));
    assert!(!is_lying(&engine.ecs, who));
}

#[test]
fn with_nothing_to_treat_them_with_they_carry_on() {
    let (mut engine, who, _) = ward(&[5]);
    hurt(&mut engine, who, DamageKind::Brute, BodyPart::Chest, 3400);
    for _ in 0..50 {
        engine.tick();
        assert_eq!(job(&engine, who), None);
    }
    // No dressings, but a pill will do.
    supply(&mut engine, BICARIDINE, 2);
    let works = |e: &mut GameEngine| body(e, who).part(BodyPart::Chest).brute < 3000;
    assert!(until(&mut engine, 900, works));
    assert_eq!(held(&engine, who, BICARIDINE), 0);
}

#[test]
fn who_cannot_get_up_is_fed() {
    let (mut engine, who, _) = ward(&[1]);
    supply(&mut engine, RATION, 2);
    collapse(&mut engine, who);
    let mut patient = engine.ecs.get_mut::<Body>(who).unwrap();
    patient.hunger = 1200;
    // Stable, so that they last.
    let drug = crate::game::medical::Reagent::Inaprovaline;
    patient.reagents.add(drug, 5000);
    let fed = |e: &mut GameEngine| body(e, who).hunger < 600;
    assert!(
        until(&mut engine, 900, fed),
        "{}",
        body(&engine, who).hunger
    );
}

#[test]
fn care_goes_on_after_a_save() {
    let (mut engine, who, carers) = ward(&[3]);
    supply(&mut engine, EPINEPHRINE, 1);
    collapse(&mut engine, who);
    let dragged = |e: &mut GameEngine| e.ecs.get::<crate::game::pull::Pulling>(carers[0]).is_some();
    assert!(until(&mut engine, 400, dragged));
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    for _ in 0..200 {
        engine.tick();
        loaded.tick();
    }
    assert_eq!(at(&engine, who), BED);
    assert_eq!(engine.canonical_hash(), loaded.canonical_hash());
}
