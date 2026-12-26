use super::*;
use crate::game::ai::raiders::{spawn_raider, RAIDER_FACTION};
use crate::game::equipment::EquipSlot;
use crate::game::pawn_orders::{OrderQueue, PawnOrder};
use crate::game::test_support::*;
use crate::game::world::{Item, MoveIntent};
use crate::game::GameEngine;

const PISTOL: u16 = 85;
const FATIGUES: u16 = 136;
const BACKPACK: u16 = 18;

/// The test room: its player at (5, 5), stripped, and a raider who is down
/// at (6, 5).
fn room() -> (GameEngine, Entity, Entity) {
    let mut engine = engine_with_test_room();
    let who = engine.player().unwrap();
    strip(&mut engine, who);
    let at = player_pos(&engine);
    let from = spawn_raider(&mut engine.ecs, at.with_xy(at.x + 1, at.y), RAIDER_FACTION);
    hurt(&mut engine, from, false);
    (engine, who, from)
}

/// Down, or dead.
fn hurt(engine: &mut GameEngine, who: Entity, dead: bool) {
    let mut body = engine.ecs.get_mut::<Body>(who).unwrap();
    body.oxy = 15_000;
    body.dead = dead;
    assert!(dead || is_downed(&engine.ecs, who));
}

fn id(engine: &GameEngine, e: Entity) -> u64 {
    engine.ecs.get::<PersistId>(e).unwrap().0
}

fn worn(engine: &GameEngine, who: Entity, slot: EquipSlot) -> Option<Entity> {
    engine.ecs.get::<Equipment>(who).unwrap().get(slot)
}

fn loot(engine: &mut GameEngine, from: Entity, item: Option<Entity>) {
    let command = PlayerCommand::Loot {
        from: id(engine, from),
        item: item.map(|i| id(engine, i)),
    };
    engine.enqueue(command);
}

fn is_looting(engine: &GameEngine, who: Entity) -> bool {
    engine.ecs.get::<Looting>(who).is_some()
}

fn finish(engine: &mut GameEngine, who: Entity) {
    engine.tick();
    for _ in 0..300 {
        if !is_looting(engine, who) {
            return;
        }
        engine.tick();
    }
    panic!("still at it");
}

/// The kinds lying at `at`, sorted.
fn lying(engine: &GameEngine, at: Position) -> Vec<u16> {
    let mut kinds: Vec<u16> = read::with::<Item>(&engine.ecs)
        .filter(|(e, _)| e.get::<Position>() == Some(&at))
        .map(|(_, i)| i.item_type_id)
        .collect();
    kinds.sort_unstable();
    kinds
}

#[test]
fn a_gun_in_hand_comes_away_at_once() {
    let (mut engine, who, from) = room();
    let gun = worn(&engine, from, EquipSlot::LeftHand).unwrap();
    loot(&mut engine, from, Some(gun));
    engine.tick();
    assert_eq!(worn(&engine, who, EquipSlot::LeftHand), Some(gun));
    assert_eq!(worn(&engine, from, EquipSlot::LeftHand), None);
    assert!(!is_looting(&engine, who));
}

#[test]
fn clothes_take_their_slots_time() {
    let (mut engine, who, from) = room();
    let ticks = engine.defs().slot(EquipSlot::Jumpsuit).strip_ticks;
    assert_eq!(ticks, 20, "two seconds");
    let clothes = worn(&engine, from, EquipSlot::Jumpsuit).unwrap();
    loot(&mut engine, from, Some(clothes));
    engine.tick();
    for _ in 1..ticks {
        engine.tick();
        assert_eq!(worn(&engine, from, EquipSlot::Jumpsuit), Some(clothes));
    }
    engine.tick();
    assert_eq!(worn(&engine, from, EquipSlot::Jumpsuit), None);
    assert_eq!(held(&engine, who, FATIGUES), 1);
}

#[test]
fn moving_off_or_their_getting_up_breaks_it_off() {
    for gets_up in [false, true] {
        let (mut engine, who, from) = room();
        let clothes = worn(&engine, from, EquipSlot::Jumpsuit);
        loot(&mut engine, from, clothes);
        engine.tick();
        assert!(is_looting(&engine, who));
        if gets_up {
            engine.ecs.get_mut::<Body>(from).unwrap().oxy = 0;
        } else {
            engine.enqueue(PlayerCommand::Move(MoveIntent::left()));
        }
        for _ in 0..5 {
            engine.tick();
        }
        assert!(!is_looting(&engine, who), "gets up: {gets_up}");
        assert_eq!(worn(&engine, from, EquipSlot::Jumpsuit), clothes);
    }
}

#[test]
fn everything_goes_and_what_does_not_fit_lies_by_them() {
    let (mut engine, who, from) = room();
    let had: usize = carried::carried(&engine.ecs, from).len();
    loot(&mut engine, from, None);
    finish(&mut engine, who);
    assert_eq!(carried::carried(&engine.ecs, from).len(), 0);
    assert!(held(&engine, who, PISTOL) == 1, "the gun first");
    let by_them = *engine.ecs.get::<Position>(from).unwrap();
    let floor = lying(&engine, by_them).len();
    let has = carried::carried(&engine.ecs, who).len();
    assert_eq!((has, floor), (2, had - 2), "two hands full, the rest there");
}

#[test]
fn things_in_a_bag_are_taken_out_of_it_or_with_it() {
    for whole in [false, true] {
        let (mut engine, who, from) = room();
        let bag = engine.defs().new_item(BACKPACK, 1);
        let bag = engine.spawn_with_id(bag);
        assert!(engine.defs().item(BACKPACK).unwrap().storage.is_some());
        let steel = engine.defs().new_item(4, 3);
        let steel = engine.spawn_with_id(steel);
        engine
            .ecs
            .entity_mut(bag)
            .insert(crate::game::equipment::Contents(vec![steel]));
        let mut equipment = engine.ecs.get_mut::<Equipment>(from).unwrap();
        equipment.set(EquipSlot::Back, Some(bag));
        loot(&mut engine, from, Some(if whole { bag } else { steel }));
        engine.tick();
        assert_eq!(held(&engine, who, 4), 3);
        assert_eq!(held(&engine, who, BACKPACK), u16::from(whole));
    }
}

#[test]
fn only_the_dead_and_enemies_who_are_down() {
    let (mut engine, who, from) = room();
    assert!(may_loot(&engine.ecs, who, from));
    assert!(!may_loot(&engine.ecs, from, from), "never oneself");
    engine.ecs.get_mut::<Body>(from).unwrap().oxy = 0;
    assert!(!may_loot(&engine.ecs, who, from), "on their feet");
    // One of ours: hurt, no; dead, yes.
    let ours = crate::game::allegiance::Allegiance(GridOwner::Player);
    engine.ecs.entity_mut(from).insert(ours);
    hurt(&mut engine, from, false);
    assert!(!may_loot(&engine.ecs, who, from));
    let gun = worn(&engine, from, EquipSlot::LeftHand);
    loot(&mut engine, from, gun);
    engine.tick();
    assert_eq!(worn(&engine, from, EquipSlot::LeftHand), gun);
    hurt(&mut engine, from, true);
    assert!(may_loot(&engine.ecs, who, from));
}

#[test]
fn it_takes_being_beside_them() {
    let (mut engine, who, from) = room();
    let far = engine.ecs.get::<Position>(from).unwrap().with_xy(8, 8);
    engine.ecs.entity_mut(from).insert(far);
    loot(&mut engine, from, None);
    engine.tick();
    assert!(!is_looting(&engine, who));
    assert!(worn(&engine, from, EquipSlot::LeftHand).is_some());
}

#[test]
fn more_asked_for_meanwhile_is_taken_after() {
    let (mut engine, who, from) = room();
    let shoes = worn(&engine, from, EquipSlot::Shoes);
    let mask = worn(&engine, from, EquipSlot::Mask);
    loot(&mut engine, from, shoes);
    loot(&mut engine, from, mask);
    finish(&mut engine, who);
    let hands = [EquipSlot::LeftHand, EquipSlot::RightHand];
    assert_eq!(hands.map(|h| worn(&engine, who, h)), [shoes, mask]);
}

#[test]
fn someone_sent_walks_there_takes_it_all_and_is_done() {
    let (mut engine, _, from) = room();
    engine.release_player();
    spawn_crew_at(&mut engine, 2, 2);
    let crew = crew_entity_at(&mut engine, 2, 2).unwrap();
    engine.ecs.entity_mut(crew).insert(Equipment::default());
    engine.tick(); // gives them a body
    let order = PawnOrder::Loot {
        who: id(&engine, from),
        item: None,
        at: *engine.ecs.get::<Position>(from).unwrap(),
    };
    assert_eq!(engine.order_closest(&[crew], order, false), Some(crew));
    for _ in 0..600 {
        if engine.ecs.get::<OrderQueue>(crew).is_none() {
            break;
        }
        engine.tick();
    }
    assert!(engine.ecs.get::<OrderQueue>(crew).is_none());
    assert_eq!(carried::carried(&engine.ecs, from).len(), 0);
    assert_eq!(held(&engine, crew, PISTOL), 1);
    assert_eq!(
        engine.order_closest(&[crew], order, false),
        None,
        "nothing left"
    );
}

#[test]
fn saved_half_way_it_goes_on_the_same() {
    let (mut engine, _, from) = room();
    loot(&mut engine, from, None);
    for _ in 0..30 {
        engine.tick();
    }
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    for _ in 0..100 {
        engine.tick();
        loaded.tick();
    }
    assert_eq!(engine.canonical_hash(), loaded.canonical_hash());
}
