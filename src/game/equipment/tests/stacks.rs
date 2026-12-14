//! Stacks: splitting off part of one, merging into one of the same kind,
//! taking costs and giving refunds by kind.

use super::*;
use crate::game::equipment::carried::{contents, count_kind};
use crate::game::equipment::rules::{drop_item, move_item};
use crate::game::equipment::stock::{affords, give, take_kind};
use crate::game::equipment::{Hand, ItemPlace, Refusal};

#[test]
fn moving_part_of_a_stack_splits_it_and_the_rest_merges_back() {
    let mut w = world();
    let me = person(&mut w);
    let pack = wear(&mut w, me, 18, EquipSlot::Back);
    let food = hold(&mut w, me, 2, 5);
    let next_id = w.resource::<NextPersistId>().0;
    let to = inside(&w, pack);
    assert_eq!(move_item(&mut w, me, food, 2, to), Ok(2));
    assert_eq!(count(&w, food), 3, "the hand keeps 3");
    let part = contents(&w, pack)[0];
    assert_ne!(part, food);
    assert_eq!(
        (count(&w, part), pid(&w, part)),
        (2, next_id),
        "a new item, a new id"
    );
    // The rest merges onto the stored stack; the moved entity goes.
    assert_eq!(put_in(&mut w, me, food, pack), Ok(3));
    assert_eq!(contents(&w, pack), &[part]);
    assert_eq!(count(&w, part), 5);
    assert!(w.get_entity(food).is_none(), "merged away");
}

#[test]
fn a_merge_tops_up_to_the_stack_size_and_keeps_the_rest() {
    let mut w = world();
    let me = person(&mut w);
    let pack = wear(&mut w, me, 18, EquipSlot::Back);
    let a = hold(&mut w, me, 2, 8);
    put_in(&mut w, me, a, pack).unwrap();
    let b = hold(&mut w, me, 2, 5);
    assert_eq!(put_in(&mut w, me, b, pack), Ok(5));
    assert_eq!(contents(&w, pack), &[a, b]);
    assert_eq!((count(&w, a), count(&w, b)), (10, 3));
}

#[test]
fn a_container_takes_part_of_a_stack_when_only_part_fits() {
    let mut w = world();
    let me = person(&mut w);
    let boxed = hold(&mut w, me, 19, 1);
    let food = hold(&mut w, me, 2, 8);
    put_in(&mut w, me, food, boxed).unwrap();
    let more = hold(&mut w, me, 2, 5);
    // 8 x 300 ml in a 3000 ml box leaves room for 2.
    assert_eq!(put_in(&mut w, me, more, boxed), Ok(2));
    assert_eq!(count(&w, more), 3);
    assert_eq!(count_kind(&w, me, 2), 13);
}

#[test]
fn a_hand_stack_merges_with_the_same_kind_only() {
    let mut w = world();
    let me = person(&mut w);
    let food = hold(&mut w, me, 2, 4);
    let more = hold(&mut w, me, 2, 3);
    assert_eq!(count(&w, food), 7, "a pick-up tops up the active hand");
    assert!(w.get_entity(more).is_none());
    let tool = hold(&mut w, me, 1, 1);
    let to = ItemPlace::Hand(Hand::Left);
    assert_eq!(move_item(&mut w, me, tool, 1, to), Err(Refusal::SlotTaken));
}

#[test]
fn dropping_part_of_a_stack_leaves_the_rest() {
    let mut w = world();
    let me = person(&mut w);
    let food = hold(&mut w, me, 2, 5);
    let dropped = drop_item(&mut w, me, food, 2).unwrap();
    assert_ne!(dropped, food);
    assert!(on_ground(&w, dropped));
    assert_eq!((count(&w, food), count(&w, dropped)), (3, 2));
    assert_eq!(drop_item(&mut w, me, food, 0), Err(Refusal::ZeroCount));
}

#[test]
fn costs_come_from_everything_carried_in_order() {
    let mut w = world();
    let me = person(&mut w);
    let pack = wear(&mut w, me, 18, EquipSlot::Back);
    let stored = hold(&mut w, me, 4, 10);
    put_in(&mut w, me, stored, pack).unwrap();
    let in_hand = hold(&mut w, me, 4, 3);
    assert!(affords(&w, me, &[(4, 13)]));
    assert!(!affords(&w, me, &[(4, 14)]));
    assert_eq!(take_kind(&mut w, me, 4, 14), Err(Refusal::NotEnough));
    assert_eq!(take_kind(&mut w, me, 4, 5), Ok(()));
    assert!(w.get_entity(in_hand).is_none(), "the hand is spent first");
    assert_eq!(count(&w, stored), 8);
}

#[test]
fn refunds_go_to_hands_then_storage_then_the_ground() {
    let mut w = world();
    let me = person(&mut w);
    let pack = wear(&mut w, me, 18, EquipSlot::Back);
    hold(&mut w, me, 1, 1); // the left hand is busy
    give(&mut w, me, FEET, 4, 45);
    let right = in_slot(&w, me, EquipSlot::RightHand).unwrap();
    assert_eq!(count(&w, right), 20);
    let stored: u16 = contents(&w, pack).iter().map(|&e| count(&w, e)).sum();
    assert_eq!(stored, 25);
    assert_eq!(count_kind(&w, me, 4), 45);
}
