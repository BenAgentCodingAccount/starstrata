//! Saving and loading carried items, and outfits in new games.

use super::*;
use crate::game::engine::GameEngine;
use crate::game::equipment::carried::contents;
use crate::game::state::{ComponentRecord, SimState};

/// The test room's player (in their outfit) with a box of rations in the
/// backpack and a wrench in a hand.
fn nested() -> GameEngine {
    let mut engine = GameEngine::new_with_test_room();
    let me = engine.player().unwrap();
    let w = &mut engine.ecs;
    let pack = in_slot(w, me, EquipSlot::Back).expect("the outfit has a backpack");
    let boxed = hold(w, me, 19, 1);
    put_in(w, me, boxed, pack).unwrap();
    let food = hold(w, me, 2, 4);
    put_in(w, me, food, boxed).unwrap();
    hold(w, me, 1, 1);
    engine
}

#[test]
fn nested_containers_round_trip_with_an_equal_hash() {
    let mut engine = nested();
    let state = engine.sim_state();
    let mut loaded = GameEngine::from_sim_state(&state).expect("loads");
    assert_eq!(loaded.sim_state(), state);
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    let me = loaded.player().unwrap();
    assert_eq!(
        loaded.carried_list(me),
        engine.carried_list(engine.player().unwrap())
    );
    // And they run on the same.
    for _ in 0..5 {
        engine.tick();
        loaded.tick();
    }
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
}

/// `state` with `edit` applied to the first record that has `Contents`.
fn with_contents(mut state: SimState, edit: impl Fn(&mut Vec<u64>, u64)) -> SimState {
    let record = state
        .entities
        .iter_mut()
        .find(|e| {
            e.components
                .iter()
                .any(|c| matches!(c, ComponentRecord::Contents(_)))
        })
        .unwrap();
    let own = record.id;
    for c in &mut record.components {
        if let ComponentRecord::Contents(ids) = c {
            edit(ids, own);
        }
    }
    state
}

#[test]
fn a_save_that_breaks_the_carried_invariants_is_refused() {
    let state = nested().sim_state();
    let player = state.player.unwrap();
    let ground_item = state
        .entities
        .iter()
        .find(|e| e.position().is_some() && e.id != player)
        .map(|e| e.id);
    let mut cases: Vec<(&str, SimState)> = vec![
        (
            "a container inside itself",
            with_contents(state.clone(), |ids, own| ids.push(own)),
        ),
        ("an item carried twice", {
            let first = with_contents(state.clone(), |_, _| {});
            let twice = first
                .entities
                .iter()
                .find_map(|e| {
                    e.components.iter().find_map(|c| match c {
                        ComponentRecord::Contents(ids) => Some(ids[0]),
                        _ => None,
                    })
                })
                .unwrap();
            with_contents(state.clone(), move |ids, _| ids.push(twice))
        }),
        (
            "an item nobody carries",
            with_contents(state.clone(), |ids, _| ids.clear()),
        ),
        (
            "the player carrying the player",
            with_contents(state.clone(), move |ids, _| ids.push(player)),
        ),
    ];
    if let Some(id) = ground_item {
        cases.push((
            "a ground item carried",
            with_contents(state.clone(), move |ids, _| ids.push(id)),
        ));
    }
    for (why, broken) in cases {
        assert!(GameEngine::from_sim_state(&broken).is_err(), "{why} loads");
    }
}

#[test]
fn new_games_dress_the_player_and_crew_in_their_outfits() {
    let engine = GameEngine::new_demo_scene();
    let me = engine.player().unwrap();
    let worn: Vec<EquipSlot> = engine.equipment_of(me).iter().map(|v| v.slot).collect();
    let outfit = engine
        .defs()
        .outfit(crate::game::defs::Who::Player, None)
        .unwrap();
    assert_eq!(worn.len(), outfit.worn.len());
    for w in &outfit.worn {
        assert!(worn.contains(&w.slot));
    }
    // An engineer's backpack holds cable and a box, as outfits.ron says.
    let crew: Vec<Entity> = crate::game::read::with::<crate::game::test_room::Crew>(&engine.ecs)
        .map(|(e, _)| e.id())
        .collect();
    let packs: Vec<usize> = crew
        .iter()
        .filter_map(|&c| in_slot(&engine.ecs, c, EquipSlot::Back))
        .map(|p| contents(&engine.ecs, p).len())
        .collect();
    assert!(packs.contains(&2), "cable coil and box: {packs:?}");
    // Two games are the same.
    assert_eq!(
        GameEngine::new_demo_scene().canonical_hash(),
        engine.canonical_hash()
    );
}

#[test]
fn the_look_window_lists_a_crew_members_gear() {
    let engine = GameEngine::new_demo_scene();
    let (x, y) = (67, 74); // an engineer's bunk
    let look = engine.look_at(x, y).expect("in bounds");
    let crew = look.crew.first().expect("an engineer at home");
    let gear: Vec<&str> = crew.gear.iter().map(|(_, item)| item.as_str()).collect();
    assert!(gear.contains(&"Hard Hat"), "{gear:?}");
    assert!(crew.gear.iter().any(|(slot, _)| slot == "Head"));
}

#[test]
fn views_list_slots_contents_and_the_carried_order() {
    let engine = nested();
    let me = engine.player().unwrap();
    let list = engine.carried_list(me);
    assert_eq!(list[0].name, "Wrench", "the active hand first");
    assert_eq!(
        (list[0].slot, list[0].depth),
        (Some(EquipSlot::LeftHand), 0)
    );
    let boxed = list.iter().find(|r| r.name == "Box").unwrap();
    assert_eq!(boxed.depth, 1);
    let inside = engine.container_contents(me, boxed.id);
    assert_eq!(inside.len(), 1);
    assert_eq!(
        (inside[0].kind, inside[0].count, inside[0].depth),
        (2, 4, 2)
    );
    let slots = engine.equipment_of(me);
    let back = slots.iter().find(|v| v.slot == EquipSlot::Back).unwrap();
    assert_eq!(
        (back.slot_name.as_str(), back.item.name.as_str()),
        ("Back", "Backpack")
    );
    assert!(engine.carried_mass_g(me) > 0);
}

/// A filled box dropped on the floor, and a stocked storage unit: their
/// contents load (they were refused as "inside a container nobody
/// carries" before storage units).
#[test]
fn a_dropped_container_keeps_its_contents_through_a_save() {
    let mut engine = nested();
    let me = engine.player().unwrap();
    let w = &mut engine.ecs;
    let pack = in_slot(w, me, EquipSlot::Back).unwrap();
    crate::game::equipment::rules::drop_item(w, me, pack, 1).unwrap();
    assert!(!contents(w, pack).is_empty());
    let state = engine.sim_state();
    let loaded = GameEngine::from_sim_state(&state).expect("loads");
    assert_eq!(loaded.sim_state(), state);
}

#[test]
fn stocked_storage_units_round_trip() {
    let engine = GameEngine::new_demo_scene();
    let state = engine.sim_state();
    let loaded = GameEngine::from_sim_state(&state).expect("loads");
    assert_eq!(loaded.sim_state(), state);
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
}
