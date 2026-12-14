//! Containers: size, tags, room, nesting, and dropping one with its
//! contents.

use super::*;
use crate::game::equipment::carried::contents;
use crate::game::equipment::rules::{can_move, drop_item, move_item, store, take_out};
use crate::game::equipment::{Hand, ItemPlace, Refusal};

/// A character wearing a backpack; the backpack.
fn packed() -> (World, Entity, Entity) {
    let mut w = world();
    let me = person(&mut w);
    let pack = wear(&mut w, me, 18, EquipSlot::Back);
    (w, me, pack)
}

#[test]
fn a_backpack_does_not_go_in_a_backpack() {
    let (mut w, me, pack) = packed();
    let other = hold(&mut w, me, 18, 1);
    assert_eq!(put_in(&mut w, me, other, pack), Err(Refusal::TooBig));
}

#[test]
fn a_box_goes_in_a_backpack_and_things_in_the_box() {
    let (mut w, me, pack) = packed();
    let boxed = hold(&mut w, me, 19, 1);
    assert_eq!(put_in(&mut w, me, boxed, pack), Ok(1));
    let food = hold(&mut w, me, 2, 3);
    assert_eq!(put_in(&mut w, me, food, boxed), Ok(3));
    assert_eq!(contents(&w, pack), &[boxed]);
    assert_eq!(contents(&w, boxed), &[food]);
}

#[test]
fn a_container_never_goes_inside_itself_or_what_it_holds() {
    let (mut w, me, pack) = packed();
    let boxed = hold(&mut w, me, 19, 1);
    assert_eq!(put_in(&mut w, me, boxed, boxed), Err(Refusal::IntoItself));
    put_in(&mut w, me, boxed, pack).unwrap();
    let to = inside(&w, boxed);
    assert_eq!(can_move(&w, me, pack, to), Err(Refusal::IntoItself));
}

#[test]
fn a_container_takes_only_its_tags() {
    let mut w = world();
    let me = person(&mut w);
    wear(&mut w, me, 7, EquipSlot::Jumpsuit);
    let belt = wear(&mut w, me, 17, EquipSlot::Belt);
    let food = hold(&mut w, me, 2, 1);
    assert_eq!(put_in(&mut w, me, food, belt), Err(Refusal::NotAllowed));
    let light = hold(&mut w, me, 23, 1);
    assert_eq!(put_in(&mut w, me, light, belt), Ok(1));
}

#[test]
fn a_full_container_takes_what_fits_then_refuses() {
    let (mut w, me, _) = packed();
    let boxed = hold(&mut w, me, 19, 1);
    // A box holds 3000 ml: ten rations of 300 ml, not eleven.
    let food = hold(&mut w, me, 2, 10);
    assert_eq!(put_in(&mut w, me, food, boxed), Ok(10));
    let more = hold(&mut w, me, 2, 5);
    assert_eq!(put_in(&mut w, me, more, boxed), Err(Refusal::Full));
}

#[test]
fn not_a_container_is_refused() {
    let mut w = world();
    let me = person(&mut w);
    let tool = hold(&mut w, me, 1, 1);
    let food = hold(&mut w, me, 2, 1);
    assert_eq!(put_in(&mut w, me, food, tool), Err(Refusal::NotAContainer));
    assert_eq!(store(&mut w, me, food, 9999), Err(Refusal::NoSuchItem));
}

#[test]
fn a_dropped_container_keeps_its_contents_and_id() {
    let (mut w, me, pack) = packed();
    let food = hold(&mut w, me, 2, 4);
    put_in(&mut w, me, food, pack).unwrap();
    let id = pid(&w, pack);
    assert_eq!(drop_item(&mut w, me, pack, 1), Ok(pack));
    assert!(on_ground(&w, pack));
    assert_eq!(pid(&w, pack), id);
    assert_eq!(contents(&w, pack), &[food]);
    assert!(
        w.get::<Position>(food).is_none(),
        "contents are carried by the pack"
    );
    assert!(crate::game::equipment::carried(&w, me).is_empty());
}

#[test]
fn taking_out_goes_to_a_free_hand() {
    let (mut w, me, pack) = packed();
    let food = hold(&mut w, me, 2, 2);
    put_in(&mut w, me, food, pack).unwrap();
    hold(&mut w, me, 1, 1); // the left (active) hand is busy
    assert_eq!(take_out(&mut w, me, food), Ok(2));
    assert_eq!(in_slot(&w, me, Hand::Right.slot()), Some(food));
    assert!(
        w.get::<crate::game::equipment::Contents>(pack).is_none(),
        "no empty contents"
    );
    let to = ItemPlace::Hand(Hand::Left);
    assert_eq!(move_item(&mut w, me, food, 1, to), Err(Refusal::SlotTaken));
}
