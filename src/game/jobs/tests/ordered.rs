//! Operations the player ordered: the surgeon fetches just the part that
//! was chosen, swaps it in and the order is done.

use super::care::{at, body, hurt, supply, ward};
use super::surgeon::{furnish, kit, SURGICAL_KIT, TABLE};
use super::*;
use crate::game::crafting::{self, Ware};
use crate::game::jobs::{waiting, Waiting};
use crate::game::medical::orders::orders_of;
use crate::game::medical::{
    Body, BodyPart, DamageKind, MedicalOrder, Operation, Organ, OrganStats,
};
use crate::game::world::PlayerCommand;

const ARM: u16 = 155;
const SALVAGE_ARM: u16 = 158;
const BIONIC_ARM: u16 = 162;

fn id_of(engine: &GameEngine, who: Entity) -> u64 {
    engine.ecs.get::<PersistId>(who).unwrap().0
}

/// A bionic arm put together at `level` of plain components.
fn arm(engine: &mut GameEngine, level: u8) -> (u64, Ware) {
    let fill: Vec<Ware> = [142u16, 141, 146].map(Ware::from).to_vec();
    let variant = crafting::make(&mut engine.ecs, BIONIC_ARM, &fill, level);
    let item = Item {
        variant,
        ..engine.defs().new_item(BIONIC_ARM, 1)
    };
    let item = engine.spawn_with_id((Position::primary(3, 8), item));
    let ware = Ware {
        item: BIONIC_ARM,
        variant,
    };
    (id_of(engine, item), ware)
}

fn why(engine: &GameEngine, who: Entity) -> Vec<Waiting> {
    waiting(&engine.ecs, engine.grids(), who)
}

fn on_ground(engine: &GameEngine, kind: u16) -> usize {
    crate::game::read::with::<Item>(&engine.ecs)
        .filter(|(e, i)| i.item_type_id == kind && e.contains::<Position>())
        .count()
}

/// A ward with a table and tools, and an order for the worse of two arms.
fn ordered(level: u8) -> (GameEngine, Entity, Entity, (u64, Ware)) {
    let (mut engine, who, carers) = ward(&[level]);
    furnish(&mut engine);
    kit(&mut engine, SURGICAL_KIT);
    let _better = arm(&mut engine, 10);
    let chosen = arm(&mut engine, 2);
    let order = MedicalOrder::Install {
        organ: Organ::RightArm,
        item: chosen.0,
    };
    let id = id_of(&engine, who);
    assert!(engine.order_care(id, order));
    (engine, who, carers[0], chosen)
}

#[test]
fn a_surgeon_swaps_in_just_the_arm_that_was_chosen() {
    let (mut engine, who, _, chosen) = ordered(5);
    let open = |e: &mut GameEngine| e.ecs.get::<Operation>(who).is_some();
    assert!(until(&mut engine, 600, open), "{:?}", why(&engine, who));
    assert_eq!(at(&engine, who), TABLE);
    let closed = |e: &mut GameEngine| e.ecs.get::<Operation>(who).is_none();
    assert!(until(&mut engine, 1200, closed));
    let its = body(&engine, who).socket(Organ::RightArm).unwrap();
    assert_eq!(its.ware, Some(chosen.1), "and not the better one");
    assert!(!its.grown);
    assert_ne!(its.stats, OrganStats::HUMAN);
    assert_ne!(body(&engine, who).abilities.work, 1000);
    assert_eq!(on_ground(&engine, ARM), 1, "their own lies there");
    assert!(orders_of(&engine.ecs, who).is_empty());
    let id = id_of(&engine, who);
    let left = engine.part_choices(id, Organ::LeftArm);
    assert_eq!(left.len(), 2, "the better arm and their own: {left:?}");
}

#[test]
fn it_all_goes_the_same_after_a_save() {
    let (mut engine, who, ..) = ordered(5);
    let open = |e: &mut GameEngine| e.ecs.get::<Operation>(who).is_some();
    let queued = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    assert_eq!(queued.canonical_hash(), engine.canonical_hash());
    assert!(until(&mut engine, 600, open));
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    for _ in 0..600 {
        engine.tick();
        loaded.tick();
    }
    assert!(body(&engine, who).is_made(Organ::RightArm));
    assert_eq!(engine.canonical_hash(), loaded.canonical_hash());
}

#[test]
fn an_order_waits_and_says_what_for() {
    let (mut engine, who, carer, chosen) = ordered(2);
    assert_eq!(why(&engine, who), [Waiting::Surgeon(3)]);
    let skills = crate::game::skills::Skills([4; crate::game::defs::SKILL_COUNT]);
    engine.ecs.entity_mut(carer).insert(skills);
    assert_eq!(why(&engine, who), [Waiting::No]);
    let id = id_of(&engine, who);
    assert!(engine.order_care(id, MedicalOrder::Extract(Organ::Liver)));
    assert_eq!(why(&engine, who), [Waiting::No, Waiting::Turn]);
    let (x, y) = TABLE;
    let map = &mut engine.base_level_mut().tile_map;
    map.set_tile(x, y, TileKind::Floor).unwrap();
    map.set_tile(super::care::BED.0, super::care::BED.1, TileKind::Floor)
        .unwrap();
    assert_eq!(why(&engine, who)[0], Waiting::Table);
    let part = crate::game::persist_index::by_id(&engine.ecs, chosen.0).unwrap();
    engine.ecs.despawn(part);
    assert_eq!(why(&engine, who)[0], Waiting::PartGone);
    assert!(engine.cancel_care(id, 1) && engine.cancel_care(id, 0));
    assert!(orders_of(&engine.ecs, who).is_empty());
    assert!(!engine.cancel_care(id, 0));
}

#[test]
fn what_makes_no_sense_is_not_ordered() {
    let (mut engine, who, ..) = ward(&[5]);
    let id = id_of(&engine, who);
    let salvage = supply(&mut engine, SALVAGE_ARM, 1);
    let item = id_of(&engine, salvage);
    let into = |organ| MedicalOrder::Install { organ, item };
    assert!(!engine.order_care(id, into(Organ::LeftLeg)), "it is an arm");
    assert!(!engine.order_care(id, MedicalOrder::Extract(Organ::Brain)));
    assert!(engine.order_care(id, into(Organ::LeftArm)));
    // One part goes into one socket.
    assert!(engine.order_care(id, into(Organ::RightArm)));
    assert_eq!(orders_of(&engine.ecs, who), [into(Organ::RightArm)]);
}

#[test]
fn ordered_tended_small_wounds_are_treated_too() {
    const BRUISE_PACK: u16 = 49;
    let (mut engine, who, _) = ward(&[5]);
    supply(&mut engine, BRUISE_PACK, 6);
    hurt(&mut engine, who, DamageKind::Brute, BodyPart::Chest, 400);
    for _ in 0..200 {
        engine.tick();
    }
    let there = body(&engine, who).part(BodyPart::Chest).brute;
    assert!(there > 0, "nobody bothers with a scratch");
    let id = id_of(&engine, who);
    assert!(engine.order_care(id, MedicalOrder::Tend));
    let done = |e: &mut GameEngine| orders_of(&e.ecs, who).is_empty();
    assert!(until(&mut engine, 600, done));
    assert_eq!(body(&engine, who).part(BodyPart::Chest).brute, 0);
}

#[test]
fn the_dead_give_what_was_ordered_and_the_crew_mind() {
    let (mut engine, who, carers) = ward(&[5]);
    furnish(&mut engine);
    kit(&mut engine, SURGICAL_KIT);
    let id = id_of(&engine, who);
    engine.ecs.get_mut::<Body>(who).unwrap().dead = true;
    assert!(!engine.order_care(id, MedicalOrder::Tend));
    assert!(engine.order_care(id, MedicalOrder::Extract(Organ::RightArm)));
    let out = |e: &mut GameEngine| on_ground(e, ARM) == 1;
    assert!(until(&mut engine, 1500, out), "{:?}", why(&engine, who));
    let mood = engine
        .ecs
        .get::<crate::game::mood::Mood>(carers[0])
        .unwrap();
    let harvested = crate::game::mood::Cause::Harvested;
    assert!(mood.memories.iter().any(|m| m.0 == harvested));
}

#[test]
fn the_possessed_carry_an_order_out_by_hand() {
    let (mut engine, who, carers) = ward(&[1]);
    let id = id_of(&engine, who);
    let (x, y) = TABLE;
    furnish(&mut engine);
    engine
        .ecs
        .entity_mut(who)
        .insert((Position::primary(x, y), crate::game::medical::Lying));
    assert!(engine.order_care(id, MedicalOrder::Extract(Organ::LeftLeg)));
    let me = carers[0];
    engine
        .ecs
        .entity_mut(me)
        .insert(Position::primary(x + 1, y));
    engine.set_player(me);
    let mut start = Some((crate::game::medical::OperationKind::Remove, Organ::LeftLeg));
    // Scalpel, hemostat, retractor, saw: each step may take a few tries.
    for tool in [70, 71, 72, 73, 71] {
        let item = engine.defs().new_item(tool, 1);
        let item = engine.spawn_with_id(item);
        let mut e = Equipment::default();
        e.set(crate::game::equipment::EquipSlot::LeftHand, Some(item));
        e.active = crate::game::equipment::Hand::Left;
        engine.ecs.entity_mut(me).insert(e);
        let done = |e: &GameEngine| e.ecs.get::<Operation>(who).map_or(0, |o| o.done);
        let before = done(&engine);
        for _ in 0..60 {
            if done(&engine) > before {
                break;
            }
            engine.enqueue(PlayerCommand::Operate { patient: id, start });
            engine.tick();
            if engine.ecs.get::<Operation>(who).is_some() {
                start = None;
            }
        }
    }
    assert!(body(&engine, who).is_missing(Organ::LeftLeg));
    assert!(orders_of(&engine.ecs, who).is_empty());
}
