//! Encumbrance: the extra ticks per step for carried mass and the hard
//! limit on pick-ups (built-in `encumbrance.ron`: soft 20 kg, hard 50 kg;
//! Steel Sheet, kind 4, is 1 kg in stacks of 20; Cable Coil, kind 5, is
//! 50 g).

use super::*;
use crate::game::equipment::carried::contents;
use crate::game::equipment::load::{extra_step_ticks, mass_room};
use crate::game::equipment::rules::{pick_up, pickup_room};
use crate::game::equipment::stock::give;
use crate::game::equipment::{carried_mass_g, Contents, Refusal};

#[test]
fn exactly_the_soft_limit_is_no_slowdown_and_one_gram_more_is() {
    let mut w = world();
    let me = person(&mut w);
    hold(&mut w, me, 4, 20);
    assert_eq!(carried_mass_g(&w, me), 20_000);
    assert_eq!(extra_step_ticks(&w, me), 0);
    hold(&mut w, me, 5, 1);
    assert_eq!(extra_step_ticks(&w, me), 1);
}

#[test]
fn nobody_without_equipment_is_slowed() {
    let mut w = world();
    let nobody = spawn_with_id(&mut w, FEET);
    assert_eq!(extra_step_ticks(&w, nobody), 0);
}

/// A person wearing a backpack and holding 40 Steel Sheets: 41.2 kg.
fn heavy(w: &mut World) -> Entity {
    let me = person(w);
    wear(w, me, 18, EquipSlot::Back);
    hold(w, me, 4, 20);
    hold(w, me, 4, 20);
    assert_eq!(carried_mass_g(w, me), 41_200);
    me
}

#[test]
fn a_pick_up_takes_the_most_of_a_stack_that_fits_under_the_hard_limit() {
    let mut w = world();
    let me = heavy(&mut w);
    let steel = ground(&mut w, 4, 20);
    assert_eq!(mass_room(&w, me, steel), 8);
    assert_eq!(pickup_room(&w, me, steel), 8);
    assert_eq!(pick_up(&mut w, me, steel, 20), Ok(8));
    assert_eq!(count(&w, steel), 12);
    assert!(on_ground(&w, steel));
    assert_eq!(carried_mass_g(&w, me), 49_200);
    assert_eq!(pickup_room(&w, me, steel), 0);
    assert_eq!(pick_up(&mut w, me, steel, 1), Err(Refusal::TooHeavy));
    assert_eq!(count(&w, steel), 12, "nothing changed");
    // Something light still fits.
    let cable = ground(&mut w, 5, 1);
    assert_eq!(pick_up(&mut w, me, cable, 1), Ok(1));
}

#[test]
fn a_full_container_comes_whole_or_not_at_all() {
    let mut w = world();
    let me = heavy(&mut w);
    hold(&mut w, me, 4, 8);
    // 800 g free: a 300 g box holding 2 rations (500 g) weighs 800 g.
    let boxed = ground(&mut w, 19, 1);
    let two = w.resource::<Defs>().new_item(2, 2);
    let food = spawn_with_id(&mut w, two);
    w.entity_mut(boxed).insert(Contents(vec![food]));
    assert_eq!(mass_room(&w, me, boxed), 1);
    let one = w.resource::<Defs>().new_item(2, 1);
    let more = spawn_with_id(&mut w, one);
    w.get_mut::<Contents>(boxed).unwrap().0.push(more);
    assert_eq!(mass_room(&w, me, boxed), 0);
    assert_eq!(pick_up(&mut w, me, boxed, 1), Err(Refusal::TooHeavy));
    assert_eq!(contents(&w, boxed), &[food, more]);
}

#[test]
fn with_no_room_anywhere_a_pick_up_is_refused_for_room_first() {
    let mut w = world();
    let me = person(&mut w);
    hold(&mut w, me, 4, 20);
    hold(&mut w, me, 4, 20);
    // Hands full, no worn storage, and 10 kg free: room is what's missing.
    let steel = ground(&mut w, 4, 20);
    assert_eq!(pick_up(&mut w, me, steel, 1), Err(Refusal::NoRoom));
}

#[test]
fn refunds_past_the_hard_limit_stay_on_the_ground() {
    let mut w = world();
    let me = heavy(&mut w);
    give(&mut w, me, FEET, 4, 20);
    assert_eq!(carried_mass_g(&w, me), 49_200);
    let left: Vec<u16> = {
        let mut q = w.query::<(&Item, &Position)>();
        q.iter(&w).map(|(i, _)| i.stack_count).collect()
    };
    assert_eq!(left, vec![12]);
}
