//! Unit tests for the item system: the player's item commands resolved
//! through the equipment rules. The rules themselves are tested in
//! `crate::game::equipment::tests`.

use super::*;
use crate::game::equipment::{EquipSlot, Equipment, Hand, ItemPlace};
use crate::game::test_support::*;

/// The `PersistId` of `entity`.
fn pid(engine: &GameEngine, entity: Entity) -> u64 {
    engine.ecs.get::<PersistId>(entity).unwrap().0
}

/// The item in `slot` of the player, if any.
fn in_slot(engine: &GameEngine, slot: EquipSlot) -> Option<Item> {
    let player = engine.player().unwrap();
    let item = engine.ecs.get::<Equipment>(player)?.get(slot)?;
    engine.ecs.get::<Item>(item).copied()
}

/// Stacks of `kind` on the ground at `at`.
fn ground(engine: &mut GameEngine, at: Position, kind: u16) -> Vec<u16> {
    let mut v: Vec<u16> = engine
        .ecs
        .query::<(&Position, &Item)>()
        .iter(&engine.ecs)
        .filter(|(p, i)| **p == at && i.item_type_id == kind)
        .map(|(_, i)| i.stack_count)
        .collect();
    v.sort();
    v
}

/// Stacks of `kind` on the ground at the player's feet.
fn ground_here(engine: &mut GameEngine, kind: u16) -> Vec<u16> {
    let at = player_pos(engine);
    ground(engine, at, kind)
}

/// A test room with `count` of `kind` on the player's tile; its id.
fn room_with(kind: u16, count: u16) -> (GameEngine, u64) {
    let mut engine = engine_with_test_room();
    let at = player_pos(&engine);
    let item = engine.spawn_with_id((at, crate::game::item_of_kind(kind, count)));
    let id = pid(&engine, item);
    (engine, id)
}

#[test]
fn pickup_wrench_in_demo_goes_to_the_active_hand() {
    let mut engine = GameEngine::new_demo_scene();
    let player = engine.player().unwrap();
    engine
        .ecs
        .entity_mut(player)
        .insert(Position::primary(77, 100));
    let wrench = ground_item_id_at_player(&mut engine, 1).expect("wrench at 77,100");
    engine.enqueue(PlayerCommand::PickUp {
        item: wrench,
        count: u16::MAX,
    });
    engine.tick();
    assert!(ground(&mut engine, Position::primary(77, 100), 1).is_empty());
    let held = in_slot(&engine, Hand::Left.slot()).expect("in the left hand");
    assert_eq!((held.item_type_id, held.stack_count), (1, 1));
}

#[test]
fn pickup_onto_a_held_stack_merges() {
    let (mut engine, id) = room_with(2, 3);
    engine.enqueue(PlayerCommand::PickUp { item: id, count: 3 });
    engine.tick();
    let at = player_pos(&engine);
    engine.spawn_with_id((at, crate::game::item_of_kind(2, 2)));
    let second = ground_item_id_at_player(&mut engine, 2).unwrap();
    engine.enqueue(PlayerCommand::PickUp {
        item: second,
        count: 2,
    });
    engine.tick();
    assert_eq!(
        in_slot(&engine, EquipSlot::LeftHand).unwrap().stack_count,
        5
    );
    assert!(in_slot(&engine, EquipSlot::RightHand).is_none());
}

#[test]
fn drop_and_pick_up_keep_the_persist_id() {
    let (mut engine, id) = room_with(1, 1);
    engine.enqueue(PlayerCommand::PickUp { item: id, count: 1 });
    engine.tick();
    assert!(ground_here(&mut engine, 1).is_empty());
    engine.enqueue(PlayerCommand::Drop { item: id, count: 1 });
    engine.tick();
    assert_eq!(ground_here(&mut engine, 1), vec![1]);
    assert_eq!(ground_item_id_at_player(&mut engine, 1), Some(id));
}

#[test]
fn drop_part_of_a_stack_splits_it() {
    let (mut engine, id) = room_with(2, 5);
    engine.enqueue(PlayerCommand::PickUp { item: id, count: 5 });
    engine.tick();
    engine.enqueue(PlayerCommand::Drop { item: id, count: 2 });
    engine.tick();
    assert_eq!(
        in_slot(&engine, EquipSlot::LeftHand).unwrap().stack_count,
        3
    );
    assert_eq!(ground_here(&mut engine, 2), vec![2]);
    let dropped = ground_item_id_at_player(&mut engine, 2).unwrap();
    assert_ne!(dropped, id, "the dropped part is a new item");
}

#[test]
fn drop_of_an_unknown_id_or_zero_does_nothing() {
    let (mut engine, id) = room_with(2, 5);
    engine.enqueue(PlayerCommand::PickUp { item: id, count: 5 });
    engine.tick();
    engine.enqueue(PlayerCommand::Drop {
        item: 9999,
        count: 1,
    });
    engine.enqueue(PlayerCommand::Drop { item: id, count: 0 });
    engine.tick();
    engine.tick();
    assert_eq!(
        in_slot(&engine, EquipSlot::LeftHand).unwrap().stack_count,
        5
    );
    assert!(ground_here(&mut engine, 2).is_empty());
}

#[test]
fn pickup_takes_the_requested_count() {
    let (mut engine, id) = room_with(2, 5);
    engine.enqueue(PlayerCommand::PickUp { item: id, count: 2 });
    engine.tick();
    assert_eq!(
        in_slot(&engine, EquipSlot::LeftHand).unwrap().stack_count,
        2
    );
    assert_eq!(ground_here(&mut engine, 2), vec![3]);
}

#[test]
fn pickup_with_no_room_does_nothing() {
    let (mut engine, id) = room_with(4, 5);
    let player = engine.player().unwrap();
    fill_hands(&mut engine, player);
    engine.enqueue(PlayerCommand::PickUp { item: id, count: 5 });
    engine.tick();
    assert_eq!(ground_here(&mut engine, 4), vec![5]);
}

#[test]
fn pickup_with_full_hands_quick_stores_in_the_backpack() {
    let (mut engine, id) = room_with(4, 5);
    let player = engine.player().unwrap();
    give(&mut engine, player, 1, 2); // a wrench in each hand
    engine.enqueue(PlayerCommand::PickUp { item: id, count: 5 });
    engine.tick();
    assert!(ground_here(&mut engine, 4).is_empty());
    let pack = engine
        .ecs
        .get::<Equipment>(player)
        .unwrap()
        .get(EquipSlot::Back)
        .unwrap();
    let inside = crate::game::equipment::carried::contents(&engine.ecs, pack);
    assert_eq!(engine.ecs.get::<Item>(inside[0]).unwrap().stack_count, 5);
}

#[test]
fn pickup_of_a_wrong_id_far_item_or_zero_does_nothing() {
    let (mut engine, id) = room_with(2, 5);
    let far = engine.spawn_with_id((Position::primary(8, 8), crate::game::item_of_kind(2, 1)));
    let far = pid(&engine, far);
    for command in [
        PlayerCommand::PickUp {
            item: 9999,
            count: 1,
        },
        PlayerCommand::PickUp {
            item: far,
            count: 1,
        },
        PlayerCommand::PickUp { item: id, count: 0 },
    ] {
        engine.enqueue(command);
        engine.tick();
    }
    assert!(in_slot(&engine, EquipSlot::LeftHand).is_none());
    assert_eq!(ground_here(&mut engine, 2), vec![5]);
}

#[test]
fn move_item_and_swap_hands_resolve_for_the_player() {
    let (mut engine, id) = room_with(1, 1);
    engine.enqueue(PlayerCommand::PickUp { item: id, count: 1 });
    engine.tick();
    engine.enqueue(PlayerCommand::MoveItem {
        item: id,
        count: 1,
        to: ItemPlace::Hand(Hand::Right),
    });
    engine.tick();
    assert!(in_slot(&engine, EquipSlot::LeftHand).is_none());
    assert!(in_slot(&engine, EquipSlot::RightHand).is_some());
    engine.enqueue(PlayerCommand::SwapHands);
    engine.tick();
    let player = engine.player().unwrap();
    assert_eq!(engine.active_hand(player), Some(Hand::Right));
}

#[test]
fn ground_items_two_on_tile_one_elsewhere() {
    let mut engine = engine_with_test_room();
    let at = player_pos(&engine);
    engine.spawn_with_id((at, crate::game::item_of_kind(2, 5)));
    engine.spawn_with_id((at, crate::game::item_of_kind(1, 1)));
    engine.spawn_with_id((Position::primary(7, 7), crate::game::item_of_kind(2, 3)));
    let rows = engine.ground_items();
    assert_eq!(rows.len(), 2, "only items on the player's tile");
    assert!(rows[0].id < rows[1].id);
    assert_eq!((rows[0].name.as_str(), rows[0].count), ("Ration", 5));
    assert_eq!(rows[0].fits, 5, "a hand takes the stack");
    assert_eq!((rows[1].name.as_str(), rows[1].fits), ("Wrench", 1));
}

#[test]
fn items_456_exist() {
    let names: Vec<(u16, &str, u16)> = [4, 5, 6]
        .iter()
        .map(|id| {
            let k = crate::game::items::item_kind(*id).unwrap();
            (k.id, k.name.as_str(), k.max_stack)
        })
        .collect();
    assert_eq!(
        names,
        vec![
            (4, "Steel Sheet", 20),
            (5, "Cable Coil", 20),
            (6, "Machine Parts", 5)
        ]
    );
}

#[test]
fn demo_has_three_new_stacks() {
    let mut engine = GameEngine::new_demo_scene();
    assert_eq!(ground(&mut engine, Position::primary(103, 99), 4), vec![20]);
    assert_eq!(ground(&mut engine, Position::primary(105, 99), 5), vec![10]);
    assert_eq!(ground(&mut engine, Position::primary(107, 99), 6), vec![3]);
}

/// Wrench at (77, 100): the player stands at `(x, y)` facing `f`; whether
/// a pick-up takes it off the ground.
fn wrench_pickup_from(x: u16, y: u16, f: crate::game::heading::Heading) -> bool {
    let mut engine = GameEngine::new_demo_scene();
    let player = engine.player().unwrap();
    engine
        .ecs
        .entity_mut(player)
        .insert((Position::primary(77, 100), f));
    let wrench_id = ground_item_id_at_player(&mut engine, 1).expect("wrench at 77,100");
    engine
        .ecs
        .entity_mut(player)
        .insert(Position::primary(x, y));
    engine.enqueue(PlayerCommand::PickUp {
        item: wrench_id,
        count: 1,
    });
    engine.tick();
    !engine
        .ecs
        .query::<(&PersistId, &Position)>()
        .iter(&engine.ecs)
        .any(|(p, _)| p.0 == wrench_id)
}

#[test]
fn pickup_reaches_the_front_cone_only() {
    use crate::game::heading::Heading;
    assert!(wrench_pickup_from(77, 99, Heading::S), "straight ahead");
    assert!(wrench_pickup_from(76, 99, Heading::S), "front diagonal");
    assert!(!wrench_pickup_from(76, 100, Heading::S), "to the side");
    assert!(!wrench_pickup_from(77, 101, Heading::S), "behind");
    assert!(!wrench_pickup_from(77, 98, Heading::S), "two tiles away");
}

/// What storage units hold moves through a whole tick, both ways: their
/// size comes from the tile they are on, so the map must be there to read.
#[test]
fn things_go_in_and_out_of_a_storage_unit_in_a_tick() {
    use crate::game::equipment::carried::contents;
    use crate::game::equipment::{EquipSlot, ItemPlace};
    let mut engine = GameEngine::new_demo_scene();
    let player = engine.player().unwrap();
    // A pistol, an EVA suit and a ration, in the armoury's and two of the storage room's.
    for (x, y, kind) in [(111, 79, 85), (103, 97, 27), (105, 95, 2)] {
        let at = Position::primary(x, y);
        *engine.ecs.get_mut::<Position>(player).unwrap() = at.with_xy(x, y + 1);
        let unit = crate::game::storage::unit_at(&engine.ecs, at).expect("a unit");
        let pid = |e: &GameEngine, id| e.ecs.get::<PersistId>(id).unwrap().0;
        let item = *contents(&engine.ecs, unit)
            .iter()
            .find(|&&i| engine.ecs.get::<Item>(i).unwrap().item_type_id == kind)
            .expect("stocked");
        let (id, store) = (pid(&engine, item), pid(&engine, unit));
        let hand = EquipSlot::RightHand;
        for (to, inside) in [
            (ItemPlace::Slot(hand), false),
            (ItemPlace::Container(store), true),
        ] {
            engine.enqueue(PlayerCommand::MoveItem {
                item: id,
                count: u16::MAX,
                to,
            });
            engine.tick();
            let held = contents(&engine.ecs, unit).contains(&item);
            assert_eq!(held, inside, "item kind {kind}");
        }
    }
}

/// Medicine is used straight from a unit too, by the medical system.
#[test]
fn a_syringe_fills_from_a_bottle_inside_a_storage_unit() {
    use crate::game::equipment::carried::contents;
    let mut engine = GameEngine::new_demo_scene();
    let player = engine.player().unwrap();
    let at = Position::primary(109, 97);
    *engine.ecs.get_mut::<Position>(player).unwrap() = at.with_xy(109, 98);
    let unit = crate::game::storage::unit_at(&engine.ecs, at).expect("a unit");
    let find = |kind| {
        let held = contents(&engine.ecs, unit).iter();
        let mut of_kind =
            held.filter(|&&i| engine.ecs.get::<Item>(i).unwrap().item_type_id == kind);
        *of_kind.next().expect("stocked")
    };
    let (syringe, bottle) = (find(34), find(35));
    let (from, to) = (pid(&engine, bottle), pid(&engine, syringe));
    engine.enqueue(PlayerCommand::TransferReagents { from, to });
    let filled = |e: &GameEngine| crate::game::medical::medicine::contents(&e.ecs, syringe);
    let before = filled(&engine);
    engine.tick();
    assert_ne!(filled(&engine), before);
}
