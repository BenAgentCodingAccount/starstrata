//! Unit tests for item systems.

use super::*;
use crate::game::test_support::*;

// --- Item system tests (acceptance criteria for #72) ---

#[test]
fn pickup_wrench_at_70_90_in_demo() {
    let mut engine = GameEngine::new_demo_scene();

    // Move player to Wrench at (70, 90)
    if let Some(player) = engine.player() {
        if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
            pos.x = 70;
            pos.y = 90;
        }
    }

    // PickUp the Wrench (whole stack, by id)
    let wrench_id = ground_item_id_at_player(&mut engine, 1).expect("wrench at 70,90");
    engine.enqueue(crate::game::world::PlayerCommand::PickUp {
        item: wrench_id,
        count: u16::MAX,
    });
    engine.tick();

    // Wrench entity should be gone
    let wrench_count = engine
        .ecs
        .query::<(Entity, &Position, &crate::game::world::Item)>()
        .iter(&engine.ecs)
        .filter(|(_, pos, item)| pos.x == 70 && pos.y == 90 && item.item_type_id == 1)
        .count();
    assert_eq!(
        wrench_count, 0,
        "Wrench entity should be despawned after pickup"
    );

    // Player inventory should have Wrench x1
    let inventory_count = engine
        .player()
        .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
        .map(|c| c.inventory.slots.iter().filter(|s| s.is_some()).count())
        .unwrap_or(0);
    assert_eq!(
        inventory_count, 1,
        "Player should have 1 inventory slot filled"
    );

    let wrench_in_inv = engine
        .player()
        .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
        .and_then(|c| {
            c.inventory
                .slots
                .iter()
                .find(|s| s.as_ref().map(|i| i.item_type_id).unwrap_or(0) == 1)
        })
        .map(|s| s.as_ref().unwrap().stack_count)
        .unwrap_or(0);
    assert_eq!(wrench_in_inv, 1, "Player should have Wrench x1");
}

#[test]
fn pickup_stacks_rations() {
    let mut engine = GameEngine::new_demo_scene();

    // Move to first Ration at (70, 104) - Ration x3
    if let Some(player) = engine.player() {
        if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
            pos.x = 70;
            pos.y = 104;
        }
    }
    let ration_id = ground_item_id_at_player(&mut engine, 2).expect("ration at 70,104");
    engine.enqueue(crate::game::world::PlayerCommand::PickUp {
        item: ration_id,
        count: u16::MAX,
    });
    engine.tick();

    // Move to second Ration at (75, 104) - Ration x2
    if let Some(player) = engine.player() {
        if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
            pos.x = 75;
            pos.y = 104;
        }
    }
    let ration_id = ground_item_id_at_player(&mut engine, 2).expect("ration at 75,104");
    engine.enqueue(crate::game::world::PlayerCommand::PickUp {
        item: ration_id,
        count: u16::MAX,
    });
    engine.tick();

    // Should have single slot with Ration x5
    let ration_count = engine
        .player()
        .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
        .and_then(|c| {
            c.inventory
                .slots
                .iter()
                .find(|s| s.as_ref().map(|i| i.item_type_id).unwrap_or(0) == 2)
                .map(|s| s.as_ref().unwrap().stack_count)
        })
        .unwrap_or(0);
    assert_eq!(ration_count, 5, "Rations should stack to x5");
}

#[test]
fn drop_and_pickup_wrench() {
    let mut engine = GameEngine::new_demo_scene();

    // Move player to Wrench at (70, 90) and pick it up
    if let Some(player) = engine.player() {
        if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
            pos.x = 70;
            pos.y = 90;
        }
    }
    let wrench_id = ground_item_id_at_player(&mut engine, 1).expect("wrench at 70,90");
    engine.enqueue(crate::game::world::PlayerCommand::PickUp {
        item: wrench_id,
        count: u16::MAX,
    });
    engine.tick();

    // Verify Wrench in inventory
    let has_wrench = engine
        .player()
        .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
        .map(|c| {
            c.inventory
                .slots
                .iter()
                .any(|s| s.as_ref().map(|i| i.item_type_id).unwrap_or(0) == 1)
        })
        .unwrap_or(false);
    assert!(has_wrench);

    // Record the PersistId of the Wrench in inventory (not directly accessible, but we can check entity count)
    let _item_count_before_drop = engine
        .ecs
        .query::<(Entity, &crate::game::world::Item)>()
        .iter(&engine.ecs)
        .count();

    // Drop the Wrench (slot 0)
    engine.enqueue(crate::game::world::PlayerCommand::Drop {
        slot: 0,
        count: u16::MAX,
    });
    engine.tick();

    // Wrench entity should be back on the tile
    let wrench_on_tile = engine
        .ecs
        .query::<(Entity, &Position, &crate::game::world::Item)>()
        .iter(&engine.ecs)
        .any(|(_, pos, item)| pos.x == 70 && pos.y == 90 && item.item_type_id == 1);
    assert!(wrench_on_tile, "Wrench should be on tile after drop");

    // Inventory should be empty
    let inventory_empty = engine
        .player()
        .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
        .map(|c| c.inventory.slots.iter().all(|s| s.is_none()))
        .unwrap_or(true);
    assert!(inventory_empty, "Inventory should be empty after drop");

    // Pick it up again (it respawned with a new PersistId)
    let wrench_id = ground_item_id_at_player(&mut engine, 1).expect("wrench at 70,90");
    engine.enqueue(crate::game::world::PlayerCommand::PickUp {
        item: wrench_id,
        count: u16::MAX,
    });
    engine.tick();

    // Wrench should be back in inventory
    let wrench_back = engine
        .player()
        .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
        .map(|c| {
            c.inventory
                .slots
                .iter()
                .any(|s| s.as_ref().map(|i| i.item_type_id).unwrap_or(0) == 1)
        })
        .unwrap_or(false);
    assert!(
        wrench_back,
        "Wrench should be back in inventory after pickup"
    );
}

#[test]
fn pickup_prefers_higher_persist_id() {
    let mut engine = GameEngine::new_demo_scene();

    // Spawn two items on same tile with different PersistIds
    let player = engine.player().unwrap();
    let player_pos = engine.ecs.get::<Position>(player).copied().unwrap();

    // Spawn first item (Wrench) - will get lower PersistId
    let item1 = engine.spawn_with_id((
        Position::primary(player_pos.x, player_pos.y),
        crate::game::item_of_kind(1, 1),
    ));

    // Spawn second item (Wrench) - will get higher PersistId
    let item2 = engine.spawn_with_id((
        Position::primary(player_pos.x, player_pos.y),
        crate::game::item_of_kind(1, 1),
    ));

    // Get their PersistIds
    let pid1 = engine
        .ecs
        .get::<crate::game::world::PersistId>(item1)
        .unwrap()
        .0;
    let pid2 = engine
        .ecs
        .get::<crate::game::world::PersistId>(item2)
        .unwrap()
        .0;
    assert!(pid2 > pid1, "Second item should have higher PersistId");

    // PickUp should take the one with higher PersistId (item2)
    engine.enqueue(crate::game::world::PlayerCommand::PickUp {
        item: pid2,
        count: u16::MAX,
    });
    engine.tick();

    // Only one Wrench should remain on tile (the lower PersistId one)
    let remaining_on_tile = engine
        .ecs
        .query::<(Entity, &Position, &crate::game::world::Item)>()
        .iter(&engine.ecs)
        .filter(|(_, pos, item)| {
            pos.x == player_pos.x && pos.y == player_pos.y && item.item_type_id == 1
        })
        .count();
    assert_eq!(
        remaining_on_tile, 1,
        "Lower PersistId item should remain on tile"
    );

    // Inventory should have 1 Wrench
    let inv_count = engine
        .player()
        .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
        .map(|c| c.inventory.slots.iter().filter(|s| s.is_some()).count())
        .unwrap_or(0);
    assert_eq!(inv_count, 1);
}

#[test]
fn pickup_full_inventory_no_space_does_nothing() {
    let mut engine = GameEngine::new_demo_scene();

    // Fill player's 10-slot inventory with unique items
    if let Some(player) = engine.player() {
        if let Some(mut inv) = engine
            .ecs
            .get_mut::<crate::game::world::ItemContainer>(player)
        {
            for (i, slot) in inv.inventory.slots.iter_mut().enumerate().take(10) {
                *slot = Some(crate::game::item_of_kind(100 + i as u16, 1));
            }
        }
    }

    // Move to Wrench at (70, 90)
    if let Some(player) = engine.player() {
        if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
            pos.x = 70;
            pos.y = 90;
        }
    }

    // Try to PickUp - should fail because inventory is full
    let wrench_id = ground_item_id_at_player(&mut engine, 1).expect("wrench at 70,90");
    engine.enqueue(crate::game::world::PlayerCommand::PickUp {
        item: wrench_id,
        count: u16::MAX,
    });
    engine.tick();

    // Wrench should still be on tile
    let wrench_on_tile = engine
        .ecs
        .query::<(Entity, &Position, &crate::game::world::Item)>()
        .iter(&engine.ecs)
        .any(|(_, pos, item)| pos.x == 70 && pos.y == 90 && item.item_type_id == 1);
    assert!(
        wrench_on_tile,
        "Wrench should remain on tile when inventory full"
    );

    // Inventory should still be full (10 items)
    let inv_filled = engine
        .player()
        .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
        .map(|c| c.inventory.slots.iter().filter(|s| s.is_some()).count())
        .unwrap_or(0);
    assert_eq!(inv_filled, 10);
}

#[test]
fn pickup_empty_tile_does_nothing() {
    let mut engine = engine_with_test_room();

    // Player starts at (5,5) with empty tile
    engine.enqueue(crate::game::world::PlayerCommand::PickUp { item: 0, count: 1 });
    engine.tick();

    // Inventory should still be empty
    let inv_empty = engine
        .player()
        .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
        .map(|c| c.inventory.slots.iter().all(|s| s.is_none()))
        .unwrap_or(true);
    assert!(inv_empty);
}

#[test]
fn drop_empty_slot_does_nothing() {
    let mut engine = engine_with_test_room();

    // Try to drop from empty slot 0
    engine.enqueue(crate::game::world::PlayerCommand::Drop {
        slot: 0,
        count: u16::MAX,
    });
    engine.tick();

    // No items should be spawned
    let item_count = engine
        .ecs
        .query::<(Entity, &crate::game::world::Item)>()
        .iter(&engine.ecs)
        .count();
    assert_eq!(item_count, 0);
}

#[test]
fn drop_out_of_range_slot_does_nothing() {
    let mut engine = engine_with_test_room();

    // Try to drop from out-of-range slot 15 (capacity is 10)
    engine.enqueue(crate::game::world::PlayerCommand::Drop {
        slot: 15,
        count: u16::MAX,
    });
    engine.tick();

    // No items should be spawned
    let item_count = engine
        .ecs
        .query::<(Entity, &crate::game::world::Item)>()
        .iter(&engine.ecs)
        .count();
    assert_eq!(item_count, 0);
}

#[test]
fn item_system_drop_split_stack_cases() {
    // Acceptance criteria: with Ration x5 in slot 0,
    // - count 2 leaves x3 in the slot and a ground item with 2;
    // - count 5 and count 99 both empty the slot and drop 5;
    // - count 0 changes nothing.
    fn ration_x5_in_slot_0(engine: &mut GameEngine) {
        let player = engine.player().expect("player");
        let player_pos = engine
            .ecs
            .get::<Position>(player)
            .copied()
            .expect("player position");
        engine.spawn_with_id((player_pos, crate::game::item_of_kind(2, 5)));
        let ration_id = ground_item_id_at_player(engine, 2).expect("ration on tile");
        engine.enqueue(PlayerCommand::PickUp {
            item: ration_id,
            count: u16::MAX,
        });
        engine.tick();
    }

    fn ration_in_slot(engine: &GameEngine) -> u16 {
        engine
            .player()
            .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
            .and_then(|c| {
                c.inventory
                    .slots
                    .iter()
                    .find(|s| s.as_ref().map(|i| i.item_type_id).unwrap_or(0) == 2)
                    .map(|s| s.as_ref().unwrap().stack_count)
            })
            .unwrap_or(0)
    }

    fn ration_on_ground(engine: &mut GameEngine, count: u16) -> u32 {
        engine
            .ecs
            .query::<(Entity, &Position, &crate::game::world::Item)>()
            .iter(&engine.ecs)
            .filter(|(_, _, item)| item.item_type_id == 2 && item.stack_count == count)
            .count() as u32
    }

    // count 2 -> slot keeps x3, ground gets x2
    {
        let mut engine = GameEngine::new_with_test_room();
        ration_x5_in_slot_0(&mut engine);
        assert_eq!(ration_in_slot(&engine), 5);
        engine.enqueue(crate::game::world::PlayerCommand::Drop { slot: 0, count: 2 });
        engine.tick();
        assert_eq!(ration_in_slot(&engine), 3, "slot should keep x3");
        assert_eq!(
            ration_on_ground(&mut engine, 2),
            1,
            "ground should have one x2 stack"
        );
    }

    // count 5 -> slot empty, ground gets x5
    {
        let mut engine = GameEngine::new_with_test_room();
        ration_x5_in_slot_0(&mut engine);
        engine.enqueue(crate::game::world::PlayerCommand::Drop { slot: 0, count: 5 });
        engine.tick();
        assert_eq!(ration_in_slot(&engine), 0, "slot should be empty");
        assert_eq!(
            ration_on_ground(&mut engine, 5),
            1,
            "ground should have one x5 stack"
        );
    }

    // count 99 (more than the stack) -> slot empty, ground gets x5
    {
        let mut engine = GameEngine::new_with_test_room();
        ration_x5_in_slot_0(&mut engine);
        engine.enqueue(crate::game::world::PlayerCommand::Drop { slot: 0, count: 99 });
        engine.tick();
        assert_eq!(ration_in_slot(&engine), 0, "slot should be empty");
        assert_eq!(
            ration_on_ground(&mut engine, 5),
            1,
            "ground should have one x5 stack"
        );
    }

    // count 0 -> nothing changes (inventory and ground untouched)
    {
        let mut engine = GameEngine::new_with_test_room();
        ration_x5_in_slot_0(&mut engine);
        engine.enqueue(crate::game::world::PlayerCommand::Drop { slot: 0, count: 0 });
        engine.tick();
        assert_eq!(ration_in_slot(&engine), 5, "slot still x5");
        assert_eq!(ration_on_ground(&mut engine, 5), 0, "nothing dropped");
    }
}

#[test]
fn pickup_takes_requested_count_from_stack() {
    // Acceptance criteria: Ration x5 on the player's tile.
    // PickUp { count: 2 } leaves Ration x3 in the slot... (ground) and +2 in inventory.
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().expect("player");
    let player_pos = engine
        .ecs
        .get::<Position>(player)
        .copied()
        .expect("player position");
    engine.spawn_with_id((player_pos, crate::game::item_of_kind(2, 5)));
    let ration_id = ground_item_id_at_player(&mut engine, 2).expect("ration on tile");

    engine.enqueue(crate::game::world::PlayerCommand::PickUp {
        item: ration_id,
        count: 2,
    });
    engine.tick();

    let ration_count = engine
        .player()
        .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
        .and_then(|c| {
            c.inventory
                .slots
                .iter()
                .find(|s| s.as_ref().map(|i| i.item_type_id).unwrap_or(0) == 2)
                .map(|s| s.as_ref().unwrap().stack_count)
        })
        .unwrap_or(0);
    assert_eq!(ration_count, 2, "inventory should have Ration x2");

    let rations_on_ground = engine
        .ecs
        .query::<(Entity, &Position, &crate::game::world::Item)>()
        .iter(&engine.ecs)
        .filter(|(_, pos, item)| {
            pos.x == player_pos.x && pos.y == player_pos.y && item.item_type_id == 2
        })
        .map(|(_, _, item)| item.stack_count)
        .collect::<Vec<_>>();
    assert_eq!(
        rations_on_ground,
        vec![3],
        "ground should have one Ration x3 stack"
    );
}

#[test]
fn pickup_limited_by_inventory_space() {
    // Acceptance criteria: with space for only 3, count 5 takes 3 and
    // the ground keeps 2.
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().expect("player");
    let player_pos = engine
        .ecs
        .get::<Position>(player)
        .copied()
        .expect("player position");
    // Ground: Ration x5.
    engine.spawn_with_id((player_pos, crate::game::item_of_kind(2, 5)));
    let ration_id = ground_item_id_at_player(&mut engine, 2).expect("ration on tile");
    // Inventory: Ration x7 in slot 0 (3 space left), rest full of wrenches.
    if let Some(mut inv) = engine
        .player()
        .and_then(|p| engine.ecs.get_mut::<crate::game::world::ItemContainer>(p))
    {
        inv.inventory.slots[0] = Some(crate::game::Item::new(2, 7, 10));
        for i in 1..inv.inventory.capacity {
            inv.inventory.slots[i] = Some(crate::game::Item::new(1, 1, 1));
        }
    }

    engine.enqueue(crate::game::world::PlayerCommand::PickUp {
        item: ration_id,
        count: 5,
    });
    engine.tick();

    let ration_count = engine
        .player()
        .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
        .and_then(|c| {
            c.inventory
                .slots
                .iter()
                .find(|s| s.as_ref().map(|i| i.item_type_id).unwrap_or(0) == 2)
                .map(|s| s.as_ref().unwrap().stack_count)
        })
        .unwrap_or(0);
    // Slot 0 had x7, took 3 → x10.
    assert_eq!(ration_count, 10, "slot should be topped up to x10");

    let rations_on_ground = engine
        .ecs
        .query::<(Entity, &Position, &crate::game::world::Item)>()
        .iter(&engine.ecs)
        .filter(|(_, pos, item)| {
            pos.x == player_pos.x && pos.y == player_pos.y && item.item_type_id == 2
        })
        .map(|(_, _, item)| item.stack_count)
        .collect::<Vec<_>>();
    assert_eq!(rations_on_ground, vec![2], "ground should keep Ration x2");
}

#[test]
fn pickup_wrong_id_does_nothing() {
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().expect("player");
    let player_pos = engine
        .ecs
        .get::<Position>(player)
        .copied()
        .expect("player position");
    engine.spawn_with_id((player_pos, crate::game::item_of_kind(2, 5)));

    engine.enqueue(crate::game::world::PlayerCommand::PickUp {
        item: 9999,
        count: 2,
    });
    engine.tick();

    // Nothing changed: no inventory, nothing on ground moved.
    let inv_empty = engine
        .player()
        .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
        .map(|c| c.inventory.slots.iter().all(|s| s.is_none()))
        .unwrap_or(true);
    assert!(inv_empty, "inventory should be empty");
    let item_count = engine
        .ecs
        .query::<(Entity, &crate::game::world::Item)>()
        .iter(&engine.ecs)
        .count();
    assert_eq!(item_count, 1, "ground item should still exist");
}

#[test]
fn pickup_item_on_other_tile_does_nothing() {
    let mut engine = GameEngine::new_with_test_room();
    // Item on a different tile.
    engine.spawn_with_id((Position::primary(7, 7), crate::game::item_of_kind(2, 5)));
    let other_id = engine
        .ecs
        .query::<(
            &crate::game::world::PersistId,
            &Position,
            &crate::game::world::Item,
        )>()
        .iter(&engine.ecs)
        .find_map(|(pid, pos, item)| {
            (pos.x == 7 && pos.y == 7 && item.item_type_id == 2).then_some(pid.0)
        })
        .expect("other tile item");

    engine.enqueue(crate::game::world::PlayerCommand::PickUp {
        item: other_id,
        count: 2,
    });
    engine.tick();

    let inv_empty = engine
        .player()
        .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
        .map(|c| c.inventory.slots.iter().all(|s| s.is_none()))
        .unwrap_or(true);
    assert!(inv_empty, "inventory should be empty");
    let item_count = engine
        .ecs
        .query::<(Entity, &crate::game::world::Item)>()
        .iter(&engine.ecs)
        .count();
    assert_eq!(item_count, 1, "item on other tile untouched");
}

#[test]
fn pickup_count_zero_does_nothing() {
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().expect("player");
    let player_pos = engine
        .ecs
        .get::<Position>(player)
        .copied()
        .expect("player position");
    engine.spawn_with_id((player_pos, crate::game::item_of_kind(2, 5)));
    let ration_id = ground_item_id_at_player(&mut engine, 2).expect("ration on tile");

    engine.enqueue(crate::game::world::PlayerCommand::PickUp {
        item: ration_id,
        count: 0,
    });
    engine.tick();

    let inv_empty = engine
        .player()
        .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
        .map(|c| c.inventory.slots.iter().all(|s| s.is_none()))
        .unwrap_or(true);
    assert!(inv_empty, "inventory should be empty");
    let item_count = engine
        .ecs
        .query::<(Entity, &crate::game::world::Item)>()
        .iter(&engine.ecs)
        .count();
    assert_eq!(item_count, 1, "ground item should still exist");
}

#[test]
fn ground_items_two_on_tile_one_elsewhere() {
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().expect("player");
    let player_pos = engine
        .ecs
        .get::<Position>(player)
        .copied()
        .expect("player position");
    // Two stacks on the player's tile, one elsewhere.
    engine.spawn_with_id((player_pos, crate::game::item_of_kind(2, 5)));
    engine.spawn_with_id((player_pos, crate::game::item_of_kind(1, 1)));
    engine.spawn_with_id((Position::primary(7, 7), crate::game::item_of_kind(2, 3)));

    let rows = engine.ground_items();
    assert_eq!(rows.len(), 2, "only items on the player's tile");
    // Ascending id.
    assert!(rows[0].id < rows[1].id);
    // Names and counts.
    assert_eq!(rows[0].name, "Ration");
    assert_eq!(rows[0].count, 5);
    assert_eq!(rows[0].fits, 5); // empty inventory, space for all
    assert_eq!(rows[1].name, "Wrench");
    assert_eq!(rows[1].count, 1);
    assert_eq!(rows[1].fits, 1);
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
    let stacks: Vec<(u16, u16)> = engine
        .ecs
        .query::<(&Position, &Item)>()
        .iter(&engine.ecs)
        .filter(|(pos, _)| pos.x == 70 && pos.y == 106)
        .map(|(_, i)| (i.item_type_id, i.stack_count))
        .collect();
    assert!(stacks.contains(&(4, 20)));
    let stacks: Vec<(u16, u16)> = engine
        .ecs
        .query::<(&Position, &Item)>()
        .iter(&engine.ecs)
        .filter(|(pos, _)| pos.x == 75 && pos.y == 106)
        .map(|(_, i)| (i.item_type_id, i.stack_count))
        .collect();
    assert!(stacks.contains(&(5, 10)));
    let stacks: Vec<(u16, u16)> = engine
        .ecs
        .query::<(&Position, &Item)>()
        .iter(&engine.ecs)
        .filter(|(pos, _)| pos.x == 80 && pos.y == 106)
        .map(|(_, i)| (i.item_type_id, i.stack_count))
        .collect();
    assert!(stacks.contains(&(6, 3)));
}

/// Wrench at (70, 90): the player stands at `(x, y)` facing `f`.
fn wrench_pickup_from(x: u16, y: u16, f: crate::game::heading::Heading) -> bool {
    let mut engine = GameEngine::new_demo_scene();
    let player = engine.player().unwrap();
    engine
        .ecs
        .entity_mut(player)
        .insert((Position::primary(70, 90), f));
    let wrench_id = ground_item_id_at_player(&mut engine, 1).expect("wrench at 70,90");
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
        .query::<&crate::game::world::PersistId>()
        .iter(&engine.ecs)
        .any(|p| p.0 == wrench_id)
}

#[test]
fn pickup_reaches_the_front_cone_only() {
    use crate::game::heading::Heading;
    assert!(wrench_pickup_from(70, 89, Heading::S), "straight ahead");
    assert!(wrench_pickup_from(69, 89, Heading::S), "front diagonal");
    assert!(!wrench_pickup_from(69, 90, Heading::S), "to the side");
    assert!(!wrench_pickup_from(70, 91, Heading::S), "behind");
    assert!(!wrench_pickup_from(70, 88, Heading::S), "two tiles away");
}
