//! Loading, unloading and reloading, through the player's commands.

use bevy_ecs::entity::Entity;

use super::ammo::{gun_load, rounds};
use super::{GunLoad, Rounds};
use crate::game::engine::GameEngine;
use crate::game::equipment::carried::item_mass_g;
use crate::game::equipment::{carried, EquipSlot, Equipment};
use crate::game::spawn_with_id;
use crate::game::test_support::{engine_with_test_room, held, strip};
use crate::game::world::{Item, PersistId, PlayerCommand};

const PISTOL: u16 = 85;
const TASER: u16 = 86;
const DART_GUN: u16 = 87;
const MAGAZINE: u16 = 88;
const CELL: u16 = 89;
const ROUND: u16 = 90;
const DART: u16 = 91;

pub(super) fn room() -> (GameEngine, Entity) {
    let mut engine = engine_with_test_room();
    let player = engine.player().unwrap();
    strip(&mut engine, player);
    (engine, player)
}

/// Put a new stack in the player's empty `slot`.
pub(super) fn hold(engine: &mut GameEngine, slot: EquipSlot, kind: u16, count: u16) -> Entity {
    let player = engine.player().unwrap();
    let item = engine.defs().new_item(kind, count);
    let item = spawn_with_id(&mut engine.ecs, item);
    let mut equipment = engine.ecs.get_mut::<Equipment>(player).unwrap();
    equipment.set(slot, Some(item));
    item
}

pub(super) fn id(engine: &GameEngine, item: Entity) -> u64 {
    engine.ecs.get::<PersistId>(item).unwrap().0
}

pub(super) fn run(engine: &mut GameEngine, command: PlayerCommand) {
    engine.enqueue(command);
    engine.tick();
}

fn load(engine: &mut GameEngine, ammo: Entity, into: Entity) {
    let (ammo, into) = (id(engine, ammo), id(engine, into));
    run(engine, PlayerCommand::LoadAmmo { ammo, into });
}

fn unload(engine: &mut GameEngine, item: Entity) {
    let item = id(engine, item);
    run(engine, PlayerCommand::Unload { item });
}

/// The one item of `kind` the player carries.
fn only(engine: &GameEngine, kind: u16) -> Entity {
    let player = engine.player().unwrap();
    let mut found = carried(&engine.ecs, player)
        .into_iter()
        .map(|c| c.item)
        .filter(|&e| engine.ecs.get::<Item>(e).unwrap().item_type_id == kind);
    let item = found.next().expect("carried");
    assert!(found.next().is_none(), "only one");
    item
}

fn loaded(fed: Option<u32>, chambered: bool) -> Option<GunLoad> {
    Some(GunLoad {
        fed,
        chambered,
        clip: None,
    })
}

#[test]
fn guns_magazines_and_cells_are_made_full() {
    let (mut engine, _) = room();
    let pistol = hold(&mut engine, EquipSlot::LeftHand, PISTOL, 1);
    let taser = hold(&mut engine, EquipSlot::RightHand, TASER, 1);
    let darts = hold(&mut engine, EquipSlot::Back, DART_GUN, 1);
    let cell = hold(&mut engine, EquipSlot::Belt, CELL, 1);
    assert_eq!(gun_load(&engine.ecs, pistol), loaded(Some(12), true));
    assert_eq!(gun_load(&engine.ecs, taser), loaded(Some(10), false));
    assert_eq!(gun_load(&engine.ecs, darts), loaded(Some(6), false));
    assert_eq!(rounds(&engine.ecs, cell), Some(10));
}

#[test]
fn ejecting_then_clearing_empties_a_pistol_and_loading_chambers() {
    let (mut engine, player) = room();
    let pistol = hold(&mut engine, EquipSlot::LeftHand, PISTOL, 1);
    unload(&mut engine, pistol);
    assert_eq!(gun_load(&engine.ecs, pistol), loaded(None, true));
    let magazine = only(&engine, MAGAZINE);
    assert_eq!(rounds(&engine.ecs, magazine), Some(12));

    strip_hand(&mut engine, EquipSlot::RightHand);
    unload(&mut engine, pistol);
    assert_eq!(gun_load(&engine.ecs, pistol), loaded(None, false));
    assert_eq!(held(&engine, player, ROUND), 1);

    strip_hand(&mut engine, EquipSlot::RightHand);
    let magazine = hold(&mut engine, EquipSlot::RightHand, MAGAZINE, 1);
    load(&mut engine, magazine, pistol);
    assert_eq!(gun_load(&engine.ecs, pistol), loaded(Some(11), true));
    assert_eq!(held(&engine, player, MAGAZINE), 0, "it went in");
}

/// Despawn what is in `slot`.
fn strip_hand(engine: &mut GameEngine, slot: EquipSlot) {
    let player = engine.player().unwrap();
    let mut equipment = engine.ecs.get_mut::<Equipment>(player).unwrap();
    let item = equipment.get(slot);
    equipment.set(slot, None);
    if let Some(item) = item {
        engine.ecs.despawn(item);
    }
}

#[test]
fn reload_swaps_in_the_fullest_magazine_and_returns_the_old_one() {
    let (mut engine, _) = room();
    let pistol = hold(&mut engine, EquipSlot::LeftHand, PISTOL, 1);
    let low = loaded(Some(2), true).unwrap();
    engine.ecs.entity_mut(pistol).insert(low);
    let worse = hold(&mut engine, EquipSlot::RightHand, MAGAZINE, 1);
    engine.ecs.entity_mut(worse).insert(Rounds(1));
    run(&mut engine, PlayerCommand::Reload);
    assert_eq!(gun_load(&engine.ecs, pistol), Some(low), "nothing better");

    engine.ecs.entity_mut(worse).insert(Rounds(9));
    run(&mut engine, PlayerCommand::Reload);
    assert_eq!(gun_load(&engine.ecs, pistol), loaded(Some(9), true));
    let old = only(&engine, MAGAZINE);
    assert_eq!(rounds(&engine.ecs, old), Some(2));
}

#[test]
fn loose_rounds_fill_up_to_what_fits() {
    let (mut engine, player) = room();
    let gun = hold(&mut engine, EquipSlot::LeftHand, DART_GUN, 1);
    let two = loaded(Some(2), false).unwrap();
    engine.ecs.entity_mut(gun).insert(two);
    hold(&mut engine, EquipSlot::RightHand, DART, 10);
    run(&mut engine, PlayerCommand::Reload);
    assert_eq!(gun_load(&engine.ecs, gun), loaded(Some(6), false));
    assert_eq!(held(&engine, player, DART), 6);
    run(&mut engine, PlayerCommand::Reload);
    assert_eq!(held(&engine, player, DART), 6, "full");
}

#[test]
fn the_wrong_ammunition_does_not_load() {
    let (mut engine, player) = room();
    let pistol = hold(&mut engine, EquipSlot::LeftHand, PISTOL, 1);
    let cell = hold(&mut engine, EquipSlot::RightHand, CELL, 1);
    load(&mut engine, cell, pistol);
    assert_eq!(gun_load(&engine.ecs, pistol), loaded(Some(12), true));
    assert_eq!(held(&engine, player, CELL), 1);
    unload(&mut engine, cell);
    assert_eq!(rounds(&engine.ecs, cell), Some(10), "charge stays in");
}

#[test]
fn loading_moves_mass_and_never_makes_or_loses_any() {
    let (mut engine, player) = room();
    let pistol = hold(&mut engine, EquipSlot::LeftHand, PISTOL, 1);
    assert_eq!(item_mass_g(&engine.ecs, pistol), 700 + 80 + 13 * 12);
    let before = engine.carried_mass_g(player);
    unload(&mut engine, pistol);
    assert_eq!(engine.carried_mass_g(player), before);
    run(&mut engine, PlayerCommand::Reload);
    assert_eq!(gun_load(&engine.ecs, pistol), loaded(Some(12), true));
    assert_eq!(engine.carried_mass_g(player), before);
}

#[test]
fn what_is_loaded_survives_a_save() {
    let (mut engine, _) = room();
    let pistol = hold(&mut engine, EquipSlot::LeftHand, PISTOL, 1);
    let load = loaded(Some(4), false);
    engine.ecs.entity_mut(pistol).insert(load.unwrap());
    let back = GameEngine::from_sim_state(&engine.sim_state()).expect("loads");
    let pistol = only(&back, PISTOL);
    assert_eq!(gun_load(&back.ecs, pistol), load);
    assert_eq!(back.canonical_hash(), engine.canonical_hash());
}
