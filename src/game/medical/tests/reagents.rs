//! Tests of reagents: mixes, each kind of effect, overdoses, the stomach,
//! and pills, syringes, bottles and medipens in the player's hands.

use super::*;
use crate::game::medical::chemistry::{metabolise, overdosed};
use crate::game::medical::medicine::{contents, take, transfer};

/// Item kinds (`items.ron`).
const BICARIDINE_PILL: u16 = 29;
const SYRINGE: u16 = 34;
const BICARIDINE_BOTTLE: u16 = 35;
const EPINEPHRINE_MEDIPEN: u16 = 47;

fn chems() -> &'static [crate::game::defs::ReagentDef] {
    &Defs::builtin().reagents
}

fn air() -> exposure::Exposure {
    exposure::Exposure {
        breath_ok: true,
        ..Default::default()
    }
}

/// A body with `amount` of `reagent` in its blood.
fn dosed(reagent: Reagent, amount: u32) -> Body {
    let mut body = Body::default();
    body.reagents.add(reagent, amount);
    body
}

/// Put `count` new items of `kind` in the player's `slot`.
fn hold(engine: &mut GameEngine, slot: EquipSlot, kind: u16, count: u16) -> Entity {
    let item = wear(engine, slot, kind);
    engine
        .ecs
        .get_mut::<crate::game::world::Item>(item)
        .unwrap()
        .stack_count = count;
    item
}

/// Treat the player with item `id` at the chest, and wait long enough for
/// any treatment to finish.
fn treat(engine: &mut GameEngine, id: u64) {
    engine.enqueue(PlayerCommand::Treat {
        item: id,
        part: BodyPart::Chest,
        patient: None,
    });
    ticks(engine, 60);
}

fn id_of(engine: &GameEngine, item: Entity) -> u64 {
    engine.ecs.get::<PersistId>(item).unwrap().0
}

#[test]
fn taking_from_a_mix_takes_each_reagent_in_proportion_and_exactly() {
    let mut mix = Reagents::of(&[(Reagent::Bicaridine, 2000), (Reagent::Kelotane, 1000)]);
    let out = mix.take(1500);
    assert_eq!(out.total(), 1500);
    assert_eq!(
        (out.get(Reagent::Bicaridine), out.get(Reagent::Kelotane)),
        (1000, 500)
    );
    assert_eq!(mix.total(), 1500);
    let mut odd = Reagents::of(&[(Reagent::Bicaridine, 1), (Reagent::Kelotane, 1)]);
    assert_eq!(odd.take(1).total(), 1, "rounding never loses any");
    assert_eq!(odd.take(10).total(), 1, "no more than there is");
}

#[test]
fn every_reagent_is_defined_once_in_order() {
    let order: Vec<Reagent> = chems().iter().map(|d| d.reagent).collect();
    assert_eq!(order, Reagent::ALL);
}

#[test]
fn bicaridine_heals_the_worst_part_and_is_used_up() {
    let def = def();
    let mut body = dosed(Reagent::Bicaridine, 100);
    body.hurt(&def, DamageKind::Brute, Some(BodyPart::LeftLeg), 3000);
    body.hurt(&def, DamageKind::Brute, Some(BodyPart::Head), 1000);
    metabolise(&def, chems(), &mut body);
    let heal = chems()[Reagent::Bicaridine.index()].heal[0].1;
    assert_eq!(body.part(BodyPart::LeftLeg).brute, 3000 - heal);
    assert_eq!(body.part(BodyPart::Head).brute, 1000);
    let metabolism = chems()[Reagent::Bicaridine.index()].metabolism;
    assert_eq!(body.reagents.get(Reagent::Bicaridine), 100 - metabolism);
    for _ in 0..100 {
        metabolise(&def, chems(), &mut body);
    }
    assert!(body.reagents.is_empty(), "used up");
}

#[test]
fn past_its_limit_a_reagent_harms() {
    let def = def();
    let limit = chems()[Reagent::Epinephrine.index()].overdose;
    let mut safe = dosed(Reagent::Epinephrine, limit);
    assert!(!overdosed(chems(), &safe));
    metabolise(&def, chems(), &mut safe);
    assert_eq!(safe.toxin, 0);
    let mut over = dosed(Reagent::Epinephrine, limit + 500);
    assert!(overdosed(chems(), &over));
    metabolise(&def, chems(), &mut over);
    assert!(over.toxin > 0);
}

#[test]
fn dylovene_clears_toxin_and_every_other_reagent() {
    let def = def();
    let mut body = dosed(Reagent::Dylovene, 1000);
    body.reagents.add(Reagent::Kelotane, 1000);
    body.toxin = 500;
    metabolise(&def, chems(), &mut body);
    assert!(body.toxin < 500);
    let k = &chems()[Reagent::Kelotane.index()];
    let purge = chems()[Reagent::Dylovene.index()].purge;
    assert_eq!(
        body.reagents.get(Reagent::Kelotane),
        1000 - purge - k.metabolism
    );
}

#[test]
fn inaprovaline_holds_a_critical_body_steady() {
    let def = def();
    let critical = |body: &mut Body| {
        body.hurt(&def, DamageKind::Brute, None, def.health + 1000);
        assert_eq!(body.stage(&def), Stage::Critical);
    };
    let mut bare = Body::default();
    critical(&mut bare);
    let mut held = dosed(Reagent::Inaprovaline, 5000);
    critical(&mut held);
    for t in 0..100 {
        life::live(rules(&def), &mut bare, &air(), life::Bed::No, t);
        life::live(rules(&def), &mut held, &air(), life::Bed::No, t);
    }
    assert!(held.oxy < bare.oxy, "held {} bare {}", held.oxy, bare.oxy);
}

#[test]
fn epinephrine_keeps_air_coming_with_a_failed_heart() {
    let def = def();
    let fail =
        |body: &mut Body| body.hurt_organ(&def, Organ::Heart, def.organ(Organ::Heart).max_damage);
    let mut bare = Body::default();
    fail(&mut bare);
    let mut held = dosed(Reagent::Epinephrine, 1500);
    fail(&mut held);
    for t in 0..20 {
        life::live(rules(&def), &mut bare, &air(), life::Bed::No, t);
        life::live(rules(&def), &mut held, &air(), life::Bed::No, t);
    }
    assert!(bare.oxy > 0);
    assert_eq!(held.oxy, 0);
}

#[test]
fn saline_refills_blood_and_coagulant_stops_bleeds() {
    let def = def();
    let mut body = dosed(Reagent::SalineGlucose, 1000);
    body.blood_lost = 5000;
    metabolise(&def, chems(), &mut body);
    assert_eq!(
        body.blood_lost,
        5000 - chems()[Reagent::SalineGlucose.index()].blood
    );
    let mut bleeding = dosed(Reagent::Coagulant, 1000);
    bleeding.bleeding[BodyPart::Chest.index()] = def.bleed.max_per_part;
    for _ in 0..def.bleed.max_per_part {
        metabolise(&def, chems(), &mut bleeding);
    }
    assert!(!bleeding.is_bleeding());
}

#[test]
fn swallowed_reagents_soak_into_the_blood_slowly() {
    let def = def();
    let mut body = Body::default();
    body.stomach.add(Reagent::Bicaridine, 1000);
    metabolise(&def, chems(), &mut body);
    assert_eq!(
        body.stomach.get(Reagent::Bicaridine),
        1000 - def.absorb_per_tick
    );
    assert!(body.reagents.get(Reagent::Bicaridine) <= def.absorb_per_tick);
}

#[test]
fn a_swallowed_pill_is_used_up_one_at_a_time() {
    let mut engine = GameEngine::new_demo_scene();
    let pills = hold(&mut engine, EquipSlot::LeftHand, BICARIDINE_PILL, 2);
    let id = id_of(&engine, pills);
    treat(&mut engine, id);
    let item = engine.ecs.get::<crate::game::world::Item>(pills).unwrap();
    assert_eq!(item.stack_count, 1);
    let body = player_body(&engine);
    assert!(body.stomach.get(Reagent::Bicaridine) > 0);
    treat(&mut engine, id);
    assert!(
        engine.ecs.get_entity(pills).is_none(),
        "the last one is gone"
    );
}

#[test]
fn a_syringe_draws_from_a_bottle_and_injects_its_load() {
    let mut engine = GameEngine::new_demo_scene();
    let syringe = hold(&mut engine, EquipSlot::LeftHand, SYRINGE, 1);
    let bottle = hold(&mut engine, EquipSlot::RightHand, BICARIDINE_BOTTLE, 1);
    let (s, b) = (id_of(&engine, syringe), id_of(&engine, bottle));
    treat(&mut engine, s);
    assert!(
        player_body(&engine).reagents.is_empty(),
        "an empty syringe does nothing"
    );
    engine.enqueue(PlayerCommand::TransferReagents { from: b, to: s });
    engine.tick();
    let full = contents(&engine.ecs, syringe).unwrap();
    assert_eq!(full.get(Reagent::Bicaridine), 1500);
    assert_eq!(contents(&engine.ecs, bottle).unwrap().total(), 1500);
    treat(&mut engine, s);
    assert!(contents(&engine.ecs, syringe).unwrap().is_empty());
    assert!(player_body(&engine).reagents.get(Reagent::Bicaridine) > 1400);
}

#[test]
fn moving_reagents_fills_only_the_room_there_is() {
    let mut engine = GameEngine::new_demo_scene();
    let syringe = hold(&mut engine, EquipSlot::LeftHand, SYRINGE, 1);
    let bottle = hold(&mut engine, EquipSlot::RightHand, BICARIDINE_BOTTLE, 1);
    assert_eq!(
        transfer(&mut engine.ecs, syringe, bottle),
        Err(MedicineRefusal::Empty)
    );
    assert_eq!(transfer(&mut engine.ecs, bottle, syringe), Ok(1500));
    assert_eq!(
        transfer(&mut engine.ecs, bottle, syringe),
        Err(MedicineRefusal::Full)
    );
    assert_eq!(transfer(&mut engine.ecs, syringe, bottle), Ok(1500));
    assert_eq!(
        transfer(&mut engine.ecs, bottle, bottle),
        Err(MedicineRefusal::NotMedicine)
    );
}

#[test]
fn a_medipen_injects_at_once_and_is_spent() {
    let mut engine = GameEngine::new_demo_scene();
    let pen = hold(&mut engine, EquipSlot::LeftHand, EPINEPHRINE_MEDIPEN, 1);
    let player = engine.player().unwrap();
    assert_eq!(take(&mut engine.ecs, player, player, pen), Ok(()));
    assert!(player_body(&engine).reagents.get(Reagent::Epinephrine) > 0);
    assert!(engine.ecs.get_entity(pen).is_none());
}

#[test]
fn bottles_and_syringes_and_reagents_come_back_from_a_save() {
    let mut engine = GameEngine::new_demo_scene();
    let syringe = hold(&mut engine, EquipSlot::LeftHand, SYRINGE, 1);
    let bottle = hold(&mut engine, EquipSlot::RightHand, BICARIDINE_BOTTLE, 1);
    let (s, b) = (id_of(&engine, syringe), id_of(&engine, bottle));
    engine.enqueue(PlayerCommand::TransferReagents { from: b, to: s });
    engine.tick();
    treat(&mut engine, s);
    engine.enqueue(PlayerCommand::TransferReagents { from: b, to: s });
    engine.tick();
    let dir = tempdir().unwrap();
    let path = dir.path().join("save.ron");
    save_game(&engine, &path).unwrap();
    let mut loaded = load_game(&path).unwrap();
    assert_eq!(player_body(&loaded), player_body(&engine));
    ticks(&mut engine, 30);
    ticks(&mut loaded, 30);
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
}
