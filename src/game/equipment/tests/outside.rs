//! Reaching into containers nobody carries: a box on the floor and a
//! storage unit. Items go in and come out as with carried containers, in
//! reach only (the tile and the eight around it), and taking them on keeps
//! the hard mass limit.

use super::*;
use crate::game::equipment::carried::contents;
use crate::game::equipment::rules::{can_move, move_item};
use crate::game::equipment::{outside, ItemPlace, Refusal, StorageUnit};
use crate::game::world::TileKind;

/// A storage unit on the tile east of [`FEET`].
fn unit(w: &mut World) -> Entity {
    spawn_with_id(
        w,
        (
            FEET.with_xy(FEET.x + 1, FEET.y),
            StorageUnit {
                kind: TileKind::Storage,
                access: Default::default(),
            },
        ),
    )
}

#[test]
fn a_held_item_goes_into_a_storage_unit_in_reach_and_comes_back_out() {
    let mut w = world();
    let me = person(&mut w);
    let store = unit(&mut w);
    let food = hold(&mut w, me, 2, 4);
    let to = ItemPlace::Container(pid(&w, store));
    assert_eq!(move_item(&mut w, me, food, 4, to), Ok(4));
    assert_eq!(contents(&w, store), &[food]);
    assert!(
        w.get::<Position>(food).is_none(),
        "hidden, not on the floor"
    );
    let back = ItemPlace::Hand(crate::game::equipment::Hand::Left);
    assert_eq!(move_item(&mut w, me, food, 4, back), Ok(4));
    assert!(contents(&w, store).is_empty());
    assert!(w.get::<crate::game::equipment::Contents>(store).is_none());
}

#[test]
fn a_box_on_the_floor_opens_where_it_lies() {
    let mut w = world();
    let me = person(&mut w);
    let boxed = ground(&mut w, 19, 1);
    let food = hold(&mut w, me, 2, 2);
    let to = ItemPlace::Container(pid(&w, boxed));
    assert_eq!(move_item(&mut w, me, food, 2, to), Ok(2));
    assert_eq!(contents(&w, boxed), &[food]);
    assert_eq!(w.get::<Position>(boxed), Some(&FEET), "the box stays put");
}

#[test]
fn a_container_two_tiles_away_is_out_of_reach() {
    let mut w = world();
    let me = person(&mut w);
    let far = spawn_with_id(
        &mut w,
        (
            FEET.with_xy(FEET.x + 2, FEET.y),
            StorageUnit {
                kind: TileKind::Storage,
                access: Default::default(),
            },
        ),
    );
    let food = hold(&mut w, me, 2, 1);
    let to = ItemPlace::Container(pid(&w, far));
    assert_eq!(can_move(&w, me, food, to), Err(Refusal::NoSuchItem));
    assert!(outside::reachable(&w, me).is_empty());
    // On another level it is out of reach too.
    let other = Position { z: 1, ..FEET };
    w.entity_mut(far).insert(other);
    assert!(outside::reachable(&w, me).is_empty());
}

#[test]
fn walking_away_puts_what_is_inside_out_of_reach() {
    let mut w = world();
    let me = person(&mut w);
    let store = unit(&mut w);
    let food = hold(&mut w, me, 2, 1);
    let to = ItemPlace::Container(pid(&w, store));
    move_item(&mut w, me, food, 1, to).unwrap();
    w.entity_mut(me).insert(FEET.with_xy(FEET.x - 3, FEET.y));
    let back = ItemPlace::Hand(crate::game::equipment::Hand::Left);
    assert_eq!(can_move(&w, me, food, back), Err(Refusal::NoSuchItem));
}

#[test]
fn taking_from_storage_keeps_the_hard_mass_limit() {
    let mut w = world();
    let me = person(&mut w);
    wear(&mut w, me, 18, EquipSlot::Back);
    hold(&mut w, me, 4, 20);
    hold(&mut w, me, 4, 20);
    let store = unit(&mut w);
    let item = w.resource::<Defs>().new_item(4, 20);
    let sheets = spawn_with_id(&mut w, item);
    w.entity_mut(store)
        .insert(crate::game::equipment::Contents(vec![sheets]));
    let pack = w
        .get::<Equipment>(me)
        .unwrap()
        .get(EquipSlot::Back)
        .unwrap();
    let to = ItemPlace::Container(pid(&w, pack));
    // 41.2 kg carried: 8.8 kg, so 8 one-kilo sheets, fit under 50 kg.
    assert_eq!(can_move(&w, me, sheets, to), Ok(8));
    assert_eq!(move_item(&mut w, me, sheets, 20, to), Ok(8));
    assert_eq!(w.get::<Item>(sheets).unwrap().stack_count, 12);
    assert_eq!(can_move(&w, me, sheets, to), Err(Refusal::TooHeavy));
}

#[test]
fn moving_within_reach_needs_no_free_mass() {
    let mut w = world();
    let me = person(&mut w);
    hold(&mut w, me, 4, 20);
    hold(&mut w, me, 4, 20);
    let store = unit(&mut w);
    let boxed = ground(&mut w, 19, 1);
    let item = w.resource::<Defs>().new_item(2, 1);
    let food = spawn_with_id(&mut w, item);
    w.entity_mut(store)
        .insert(crate::game::equipment::Contents(vec![food]));
    let to = ItemPlace::Container(pid(&w, boxed));
    assert_eq!(move_item(&mut w, me, food, 1, to), Ok(1));
    assert_eq!(contents(&w, boxed), &[food]);
}

#[test]
fn a_storage_unit_takes_items_up_to_its_tiles_storage_size() {
    let mut w = world();
    let me = person(&mut w);
    let store = unit(&mut w);
    let pack = hold(&mut w, me, 18, 1);
    // A backpack (8 L) is within a unit's 25 L item size.
    let to = ItemPlace::Container(pid(&w, store));
    assert_eq!(move_item(&mut w, me, pack, 1, to), Ok(1));
    let def = outside::storage_def(&w, store).unwrap();
    assert_eq!(def.capacity_ml, 100_000);
}
