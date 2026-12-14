//! Carrying: the carried order, the pick-up order, swapping hands and
//! carried mass.

use super::*;
use crate::game::equipment::carried::{carried, contents};
use crate::game::equipment::rules::{pick_up, pickup_room, swap_hands};
use crate::game::equipment::{carried_mass_g, Hand, Location, Refusal};

#[test]
fn pick_up_fills_the_active_hand_the_other_then_worn_storage() {
    let mut w = world();
    let me = person(&mut w);
    let pack = wear(&mut w, me, 18, EquipSlot::Back);
    wear(&mut w, me, 7, EquipSlot::Jumpsuit);
    let belt = wear(&mut w, me, 17, EquipSlot::Belt);
    let tools: Vec<Entity> = (0..4).map(|_| hold(&mut w, me, 1, 1)).collect();
    assert_eq!(in_slot(&w, me, EquipSlot::LeftHand), Some(tools[0]));
    assert_eq!(in_slot(&w, me, EquipSlot::RightHand), Some(tools[1]));
    assert_eq!(contents(&w, pack), &tools[2..], "back comes before belt");
    assert!(contents(&w, belt).is_empty());
}

#[test]
fn quick_store_goes_depth_first_and_skips_held_containers() {
    let mut w = world();
    let me = person(&mut w);
    let pack = wear(&mut w, me, 18, EquipSlot::Back);
    let boxed = hold(&mut w, me, 19, 1);
    put_in(&mut w, me, boxed, pack).unwrap();
    let held_box = hold(&mut w, me, 19, 1);
    hold(&mut w, me, 1, 1);
    // Hands full: a pick-up goes to the pack, not the box held in a hand.
    let food = hold(&mut w, me, 2, 2);
    assert_eq!(contents(&w, pack), &[boxed, food]);
    assert!(contents(&w, held_box).is_empty());
}

#[test]
fn pick_up_with_no_room_is_refused_and_changes_nothing() {
    let mut w = world();
    let me = person(&mut w);
    hold(&mut w, me, 1, 1);
    hold(&mut w, me, 1, 1);
    let food = ground(&mut w, 2, 3);
    assert_eq!(pickup_room(&w, me, food), 0);
    assert_eq!(pick_up(&mut w, me, food, 3), Err(Refusal::NoRoom));
    assert!(on_ground(&w, food));
    assert_eq!(count(&w, food), 3);
}

#[test]
fn pick_up_of_part_of_a_ground_stack_leaves_the_rest() {
    let mut w = world();
    let me = person(&mut w);
    let food = ground(&mut w, 2, 5);
    assert_eq!(pickup_room(&w, me, food), 5);
    assert_eq!(pick_up(&mut w, me, food, 2), Ok(2));
    assert_eq!(count(&w, food), 3);
    assert!(on_ground(&w, food));
    let held = in_slot(&w, me, EquipSlot::LeftHand).unwrap();
    assert_eq!(count(&w, held), 2);
}

#[test]
fn swap_hands_changes_where_a_pick_up_goes() {
    let mut w = world();
    let me = person(&mut w);
    assert_eq!(swap_hands(&mut w, me), Ok(Hand::Right));
    let tool = hold(&mut w, me, 1, 1);
    assert_eq!(in_slot(&w, me, EquipSlot::RightHand), Some(tool));
    assert_eq!(swap_hands(&mut w, me), Ok(Hand::Left));
    let other = spawn_with_id(&mut w, FEET);
    assert_eq!(swap_hands(&mut w, other), Err(Refusal::NoEquipment));
}

#[test]
fn carried_order_is_hands_then_worn_slots_depth_first() {
    let mut w = world();
    let me = person(&mut w);
    let pack = wear(&mut w, me, 18, EquipSlot::Back);
    let suit = wear(&mut w, me, 7, EquipSlot::Jumpsuit);
    let boxed = hold(&mut w, me, 19, 1);
    put_in(&mut w, me, boxed, pack).unwrap();
    let food = hold(&mut w, me, 2, 1);
    put_in(&mut w, me, food, boxed).unwrap();
    let wire = hold(&mut w, me, 5, 3);
    put_in(&mut w, me, wire, pack).unwrap();
    let left = hold(&mut w, me, 1, 1);
    let right = hold(&mut w, me, 23, 1);
    swap_hands(&mut w, me).unwrap();
    let order: Vec<(Entity, u8)> = carried(&w, me).iter().map(|c| (c.item, c.depth)).collect();
    assert_eq!(
        order,
        vec![
            (right, 0),
            (left, 0),
            (pack, 0),
            (boxed, 1),
            (food, 2),
            (wire, 1),
            (suit, 0)
        ]
    );
    let at_food = carried(&w, me)[4].at;
    assert_eq!(at_food, Location::In(boxed));
}

#[test]
fn carried_mass_counts_hands_worn_and_nested() {
    let mut w = world();
    let me = person(&mut w);
    let pack = wear(&mut w, me, 18, EquipSlot::Back); // 1200 g
    let boxed = hold(&mut w, me, 19, 1); // 300 g
    put_in(&mut w, me, boxed, pack).unwrap();
    let food = hold(&mut w, me, 2, 4); // 4 x 250 g
    put_in(&mut w, me, food, boxed).unwrap();
    hold(&mut w, me, 4, 3); // 3 x 1000 g in a hand
    assert_eq!(carried_mass_g(&w, me), 1200 + 300 + 1000 + 3000);
    let nobody = spawn_with_id(&mut w, FEET);
    assert_eq!(carried_mass_g(&w, nobody), 0);
}
