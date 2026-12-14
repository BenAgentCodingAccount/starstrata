//! Worn slots: what fits where, what needs what, and tg's dependency drop.

use super::*;
use crate::game::equipment::carried::contents;
use crate::game::equipment::rules::{can_move, move_item, unequip};
use crate::game::equipment::{Hand, ItemPlace, Refusal};

#[test]
fn equip_into_a_wrong_slot_is_refused() {
    let mut w = world();
    let me = person(&mut w);
    let wrench = hold(&mut w, me, 1, 1);
    assert_eq!(
        equip(&mut w, me, wrench, EquipSlot::Head),
        Err(Refusal::DoesNotFit)
    );
    let suit = hold(&mut w, me, 7, 1);
    assert_eq!(
        equip(&mut w, me, suit, EquipSlot::Back),
        Err(Refusal::DoesNotFit)
    );
    assert_eq!(
        in_slot(&w, me, EquipSlot::LeftHand),
        Some(wrench),
        "nothing moved"
    );
    assert_eq!(equip(&mut w, me, suit, EquipSlot::Jumpsuit), Ok(1));
}

#[test]
fn a_taken_slot_refuses_another_item() {
    let mut w = world();
    let me = person(&mut w);
    wear(&mut w, me, 7, EquipSlot::Jumpsuit);
    let other = hold(&mut w, me, 7, 1);
    assert_eq!(
        equip(&mut w, me, other, EquipSlot::Jumpsuit),
        Err(Refusal::SlotTaken)
    );
}

#[test]
fn a_pocket_needs_a_jumpsuit() {
    let mut w = world();
    let me = person(&mut w);
    let id = hold(&mut w, me, 16, 1);
    let to = ItemPlace::Slot(EquipSlot::LeftPocket);
    assert_eq!(
        can_move(&w, me, id, to),
        Err(Refusal::Needs(EquipSlot::Jumpsuit))
    );
    assert_eq!(
        equip(&mut w, me, id, EquipSlot::Id),
        Err(Refusal::Needs(EquipSlot::Jumpsuit))
    );
    wear(&mut w, me, 7, EquipSlot::Jumpsuit);
    assert_eq!(move_item(&mut w, me, id, 1, to), Ok(1));
}

#[test]
fn removing_the_jumpsuit_drops_id_belt_and_pockets_at_the_feet() {
    let mut w = world();
    let me = person(&mut w);
    let suit = wear(&mut w, me, 7, EquipSlot::Jumpsuit);
    let card = wear(&mut w, me, 16, EquipSlot::Id);
    let belt = wear(&mut w, me, 17, EquipSlot::Belt);
    let tool = hold(&mut w, me, 1, 1);
    let belt_place = inside(&w, belt);
    move_item(&mut w, me, tool, 1, belt_place).unwrap();
    let snack = hold(&mut w, me, 2, 1);
    move_item(
        &mut w,
        me,
        snack,
        1,
        ItemPlace::Slot(EquipSlot::RightPocket),
    )
    .unwrap();
    let boots = wear(&mut w, me, 14, EquipSlot::Shoes);

    assert_eq!(unequip(&mut w, me, EquipSlot::Jumpsuit), Ok(1));
    assert_eq!(in_slot(&w, me, EquipSlot::LeftHand), Some(suit));
    for dropped in [card, belt, snack] {
        assert!(on_ground(&w, dropped), "a dependent drops at the feet");
    }
    assert_eq!(contents(&w, belt), &[tool], "the belt keeps its tool");
    assert!(
        w.get::<Position>(tool).is_none(),
        "the tool stays in the belt"
    );
    assert_eq!(
        in_slot(&w, me, EquipSlot::Shoes),
        Some(boots),
        "shoes stay on"
    );
    for slot in [EquipSlot::Id, EquipSlot::Belt, EquipSlot::RightPocket] {
        assert_eq!(in_slot(&w, me, slot), None);
    }
}

#[test]
fn suit_storage_needs_a_suit_and_an_allowed_tag() {
    let mut w = world();
    let me = person(&mut w);
    let tool = hold(&mut w, me, 1, 1);
    let to = ItemPlace::Slot(EquipSlot::SuitStorage);
    assert_eq!(
        can_move(&w, me, tool, to),
        Err(Refusal::Needs(EquipSlot::OuterSuit))
    );
    let vest = wear(&mut w, me, 8, EquipSlot::OuterSuit);
    let food = hold(&mut w, me, 2, 1);
    assert_eq!(
        can_move(&w, me, food, to),
        Err(Refusal::DoesNotFit),
        "a ration is no tool"
    );
    assert_eq!(move_item(&mut w, me, tool, 1, to), Ok(1));
    // Taking the vest off drops what it held.
    assert_eq!(unequip(&mut w, me, EquipSlot::OuterSuit), Ok(1));
    assert_eq!(in_slot(&w, me, Hand::Left.slot()), Some(vest));
    assert!(on_ground(&w, tool));
}

#[test]
fn moving_an_item_to_where_it_is_is_refused() {
    let mut w = world();
    let me = person(&mut w);
    let suit = wear(&mut w, me, 7, EquipSlot::Jumpsuit);
    let to = ItemPlace::Slot(EquipSlot::Jumpsuit);
    assert_eq!(can_move(&w, me, suit, to), Err(Refusal::AlreadyThere));
}

#[test]
fn a_crew_member_equips_by_the_same_rules() {
    let mut w = world();
    let crew = spawn_with_id(&mut w, (FEET, crate::game::test_room::Crew));
    crate::game::equipment::outfit::dress(
        &mut w,
        crew,
        crate::game::defs::Who::Crew,
        Some(crate::game::routine::CrewRole::Engineer),
    );
    let hat = in_slot(&w, crew, EquipSlot::Head).expect("engineers wear a hard hat");
    assert_eq!(w.get::<Item>(hat).unwrap().item_type_id, 13);
    let hat2 = hold(&mut w, crew, 13, 1);
    assert_eq!(
        equip(&mut w, crew, hat2, EquipSlot::Head),
        Err(Refusal::SlotTaken)
    );
    assert_eq!(in_slot(&w, crew, EquipSlot::LeftHand), Some(hat2));
    assert_eq!(unequip(&mut w, crew, EquipSlot::Jumpsuit), Ok(1));
    let belt_gone = in_slot(&w, crew, EquipSlot::Belt).is_none();
    assert!(belt_gone, "the crew's belt drops with the jumpsuit too");
}
