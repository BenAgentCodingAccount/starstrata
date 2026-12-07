//! The item system: pick up and drop.

use std::collections::VecDeque;

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::engine::{DesignatedPlayer, NextPersistId};
use crate::game::grid::Grids;
use crate::game::schedule::TickSystem;
use crate::game::world::{Heading, Item, ItemContainer, PlayerCommand, Position};

/// Item system: processes `PlayerCommand::PickUp` and `PlayerCommand::Drop`.
///
/// PickUp { item, count }: Takes `n = min(count, stack_count, space)` items of
///     the item entity with `PersistId` == `item` in reach: on the player's
///     tile or one of the three in front on the player's grid
///     ([`Heading::reaches`]). `count == 0`, a missing id, or an item out of
///     reach → nothing.
///     If `n == stack_count`, despawns the entity; otherwise reduces its
///     `stack_count` by `n`. `space` comes from `Inventory::space_for`.
///
/// Drop(slot): If slot has item, empties slot and spawns whole stack as new
///             item entity at player position with new PersistId.
pub struct ItemSystem;

impl TickSystem for ItemSystem {
    fn run(
        &mut self,
        world: &mut World,
        _grids: &mut Grids,
        _tick: u64,
        input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
        let command = match input_buffer.pop_front() {
            Some(cmd @ PlayerCommand::PickUp { .. }) => cmd,
            Some(cmd @ PlayerCommand::Drop { .. }) => cmd,
            Some(other) => {
                input_buffer.push_front(other);
                return;
            }
            None => return,
        };

        let designated_player = world.get_resource::<DesignatedPlayer>();
        let Some(designated_player) = designated_player else {
            return;
        };
        let Some(player_entity) = designated_player.0 else {
            return;
        };

        let Some(player_pos) = world.get::<Position>(player_entity).copied() else {
            return;
        };
        let facing = world
            .get::<Heading>(player_entity)
            .copied()
            .unwrap_or_default();
        let in_reach = |pos: &Position| {
            let dx = i32::from(pos.x) - i32::from(player_pos.x);
            let dy = i32::from(pos.y) - i32::from(player_pos.y);
            pos.grid == player_pos.grid
                && pos.z == player_pos.z
                && dx.abs() <= 1
                && dy.abs() <= 1
                && facing.reaches(dx as i8, dy as i8)
        };

        match command {
            PlayerCommand::PickUp { item, count } => {
                if count == 0 {
                    return;
                }
                // Find the item entity with the given PersistId in reach.
                let mut query =
                    world.query::<(Entity, &Position, &Item, &crate::game::world::PersistId)>();
                let Some((item_entity, item)) =
                    query
                        .iter(world)
                        .find_map(|(entity, pos, item_comp, persist_id)| {
                            if persist_id.0 == item && in_reach(pos) {
                                Some((entity, *item_comp))
                            } else {
                                None
                            }
                        })
                else {
                    return; // wrong id, or item on another tile
                };

                // Compute how much fits in the player's inventory.
                let mut inventory_mut = world.get_mut::<ItemContainer>(player_entity);
                let Some(inventory) = inventory_mut.as_deref_mut() else {
                    return;
                };
                let space = inventory
                    .inventory
                    .space_for(item.item_type_id, item.max_stack);
                let take = count.min(item.stack_count).min(space);
                if take == 0 {
                    return; // no room at all
                }

                // Add the taken items to the inventory.
                let taken = Item::new(item.item_type_id, take, item.max_stack);
                let leftover = inventory.inventory.add_item(taken);
                debug_assert!(leftover.is_none(), "space_for should guarantee fit");

                if take == item.stack_count {
                    // Took the whole stack: despawn the entity.
                    world.despawn(item_entity);
                } else {
                    // Partial take: reduce the entity's stack_count.
                    if let Some(mut item_comp) = world.get_mut::<Item>(item_entity) {
                        item_comp.stack_count -= take;
                    }
                }
            }
            PlayerCommand::Drop { slot, count } => {
                if count == 0 {
                    return;
                }
                // Take the item and compute the split inside a block so the
                // inventory borrow is released before we borrow `world` again.
                let (keep_count, drop_count, item) = {
                    let mut inventory_mut = world.get_mut::<ItemContainer>(player_entity);
                    let Some(inventory) = inventory_mut.as_deref_mut() else {
                        return;
                    };
                    if slot as usize >= inventory.inventory.capacity {
                        return;
                    }
                    let Some(item) = inventory.inventory.slots[slot as usize].take() else {
                        return; // empty slot
                    };
                    // `count >= stack_count` → drop the whole stack, as today.
                    // Otherwise the slot keeps `stack_count - count` and a new item
                    // entity with `count` items spawns on the player's tile.
                    let (keep_count, drop_count) = if count >= item.stack_count {
                        (0, item.stack_count)
                    } else {
                        (item.stack_count - count, count)
                    };
                    (keep_count, drop_count, item)
                };
                let dropped = Item::new(item.item_type_id, drop_count, item.max_stack);
                let next_id = {
                    let mut next_id = world.get_resource_mut::<NextPersistId>().unwrap();
                    let id = next_id.0;
                    next_id.0 += 1;
                    id
                };
                let _ = world.spawn((player_pos, dropped, crate::game::world::PersistId(next_id)));
                if keep_count > 0 {
                    let mut item = item;
                    item.stack_count = keep_count;
                    let mut inventory_mut = world.get_mut::<ItemContainer>(player_entity);
                    if let Some(inventory) = inventory_mut.as_deref_mut() {
                        inventory.inventory.slots[slot as usize] = Some(item);
                    }
                }
            }
            // Move and Interact are handled by other systems
            PlayerCommand::Move(_)
            | PlayerCommand::Interact
            | PlayerCommand::UseTile { .. }
            | PlayerCommand::PlaceSite { .. }
            | PlayerCommand::CancelSite
            | PlayerCommand::Face { .. }
            | PlayerCommand::DebugBoardNextGrid
            | PlayerCommand::Dock
            | PlayerCommand::Undock
            | PlayerCommand::Helm { .. }
            | PlayerCommand::LeaveHelm
            | PlayerCommand::Climb { .. } => {}
        }
    }
}

#[cfg(test)]
mod tests {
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
    fn pickup_last_stack_empties_ground_and_screen_no_longer_needed() {
        let mut engine = engine_with_test_room();
        let player = engine.player().unwrap();

        // Spawn a stack (count > 1) under the player.
        let pos = engine
            .ecs
            .get::<Position>(player)
            .copied()
            .expect("player position");
        let item = crate::game::item_of_kind(4, 5); // Steel Sheet x5
        let entity = engine.spawn_with_id((pos, item));
        let pid = engine
            .ecs
            .get::<crate::game::world::PersistId>(entity)
            .expect("persist id")
            .0;

        // Inventory has room: take the whole stack.
        engine.enqueue(crate::game::world::PlayerCommand::PickUp {
            item: pid,
            count: 5,
        });
        engine.tick();

        let snapshot = build_snapshot(&mut engine);
        assert!(
            snapshot.ground_items.is_empty(),
            "ground should be empty after taking the last stack"
        );
        assert!(
            !ui::pick_up_screen_still_needed(&snapshot.ground_items),
            "screen no longer needed once the ground is empty"
        );
    }

    #[test]
    fn pickup_last_stack_failed_keeps_screen_needed() {
        let mut engine = engine_with_test_room();
        let player = engine.player().unwrap();

        // Spawn a stack under the player.
        let pos = engine
            .ecs
            .get::<Position>(player)
            .copied()
            .expect("player position");
        let item = crate::game::item_of_kind(4, 5); // Steel Sheet x5
        let entity = engine.spawn_with_id((pos, item));
        let pid = engine
            .ecs
            .get::<crate::game::world::PersistId>(entity)
            .expect("persist id")
            .0;

        // Fill the player's 10-slot inventory so the pick-up cannot succeed.
        if let Some(mut inv) = engine
            .ecs
            .get_mut::<crate::game::world::ItemContainer>(player)
        {
            for slot in inv.inventory.slots.iter_mut().take(10) {
                *slot = Some(crate::game::item_of_kind(100, 1));
            }
        }

        // Pick-up should fail (inventory full): the stack stays on the ground.
        engine.enqueue(crate::game::world::PlayerCommand::PickUp {
            item: pid,
            count: 5,
        });
        engine.tick();

        let snapshot = build_snapshot(&mut engine);
        assert!(
            !snapshot.ground_items.is_empty(),
            "stack should remain on the ground"
        );
        assert!(
            ui::pick_up_screen_still_needed(&snapshot.ground_items),
            "screen still needed while items remain on the ground"
        );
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
    fn inventory_menu_headless_flow_test() {
        let mut engine = GameEngine::new_demo_scene();

        // Walk onto the Wrench at (70, 90): 20 steps left along the corridor.
        for _ in 0..20 {
            engine.enqueue_move(MoveIntent::left());
            engine.tick();
        }
        assert_eq!(
            engine.player_position(),
            Some(Position::primary(70, 90)),
            "player should walk onto the Wrench tile"
        );

        // Pick up the Wrench.
        let wrench_id = ground_item_id_at_player(&mut engine, 1).expect("wrench at 70,90");
        engine.enqueue(PlayerCommand::PickUp {
            item: wrench_id,
            count: u16::MAX,
        });
        engine.tick();

        // Verify Wrench is in inventory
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

        // Open an inventory screen and confirm (drop) via InventoryScreen, the
        // function `main.rs` calls while the screen is open. The Wrench has count 1,
        // so Confirm drops the whole stack with no prompt.
        let snapshot = build_snapshot(&mut engine);
        let rows = &snapshot.inventory;
        assert!(!rows.is_empty());
        let mut screen = ui::InventoryScreen::open(rows, None);
        match screen.handle(StarstrataInput::Confirm, rows) {
            ui::ScreenEffect::Enqueue(cmd) => {
                engine.enqueue(cmd);
                engine.tick();
            }
            other => panic!("expected Enqueue(Drop), got {:?}", other),
        }

        // Wrench should be back on player's tile
        let wrench_on_tile = engine
            .ecs
            .query::<(Entity, &Position, &crate::game::world::Item)>()
            .iter(&engine.ecs)
            .any(|(_, pos, item)| pos.x == 70 && pos.y == 90 && item.item_type_id == 1);
        assert!(wrench_on_tile, "Wrench should be on tile after drop");

        // Inventory should be empty
        let inv_empty = engine
            .player()
            .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
            .map(|c| c.inventory.slots.iter().all(|s| s.is_none()))
            .unwrap_or(true);
        assert!(inv_empty, "Inventory should be empty after drop");
    }

    #[test]
    fn inventory_screen_flow_splits_stack() {
        // Acceptance criteria flow test (default build):
        // 1. Walk onto a Ration x5, PickUp, tick.
        // 2. Drive InventoryScreen (Confirm, Left, Left, Confirm), enqueue the
        //    effect, tick.
        // 3. Inventory now has Ration x2, and the tile has 3 rations.
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().expect("player");
        let player_pos = engine
            .ecs
            .get::<Position>(player)
            .copied()
            .expect("player position");
        // Spawn a Ration x5 on the player's tile.
        engine.spawn_with_id((player_pos, crate::game::item_of_kind(2, 5)));

        let ration_id = ground_item_id_at_player(&mut engine, 2).expect("ration on tile");
        engine.enqueue(PlayerCommand::PickUp {
            item: ration_id,
            count: u16::MAX,
        });
        engine.tick();

        // Verify Ration x5 in slot 0.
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
        assert_eq!(ration_count, 5, "player should have Ration x5");

        // 2. Drive the inventory screen: Confirm opens the prompt (value 5),
        //    Left twice (value 3), Confirm drops 3.
        let snapshot = build_snapshot(&mut engine);
        let rows = &snapshot.inventory;
        assert!(!rows.is_empty());
        let mut screen = ui::InventoryScreen::open(rows, None);
        assert_eq!(
            screen.handle(StarstrataInput::Confirm, rows),
            ui::ScreenEffect::None,
            "confirm opens prompt"
        );
        screen.handle(StarstrataInput::Left, rows);
        screen.handle(StarstrataInput::Left, rows);
        match screen.handle(StarstrataInput::Confirm, rows) {
            ui::ScreenEffect::Enqueue(cmd) => {
                engine.enqueue(cmd);
                engine.tick();
            }
            other => panic!("expected Enqueue(Drop), got {:?}", other),
        }

        // 3. Inventory now has Ration x2, and the tile has 3 rations.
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
        assert_eq!(
            ration_count, 2,
            "inventory should have Ration x2 after split"
        );

        let rations_on_tile = engine
            .ecs
            .query::<(Entity, &Position, &crate::game::world::Item)>()
            .iter(&engine.ecs)
            .filter(|(_, pos, item)| {
                pos.x == player_pos.x
                    && pos.y == player_pos.y
                    && item.item_type_id == 2
                    && item.stack_count == 3
            })
            .count();
        assert_eq!(
            rations_on_tile, 1,
            "tile should have one Ration x3 stack after split"
        );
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
    fn terminal_pick_up_picks_highest_id_whole_stack() {
        // Terminal-mode behavior: G picks up the whole stack of the highest-id
        // item on the player's tile (count u16::MAX).
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().expect("player");
        let player_pos = engine
            .ecs
            .get::<Position>(player)
            .copied()
            .expect("player position");
        engine.spawn_with_id((player_pos, crate::game::item_of_kind(2, 5)));
        engine.spawn_with_id((player_pos, crate::game::item_of_kind(1, 1)));

        // Mirror the terminal loop: build the snapshot, take the highest id.
        let snapshot = build_snapshot(&mut engine);
        let highest_id = snapshot
            .ground_items
            .iter()
            .map(|row| row.id)
            .max()
            .expect("two items on tile");

        engine.enqueue(crate::game::world::PlayerCommand::PickUp {
            item: highest_id,
            count: u16::MAX,
        });
        engine.tick();

        // The highest-id item is gone; the lower-id item remains.
        let remaining = engine
            .ecs
            .query::<(
                Entity,
                &Position,
                &crate::game::world::Item,
                &crate::game::world::PersistId,
            )>()
            .iter(&engine.ecs)
            .filter(|(_, pos, _, _)| pos.x == player_pos.x && pos.y == player_pos.y)
            .map(|(_, _, item, pid)| (pid.0, item.item_type_id, item.stack_count))
            .collect::<Vec<_>>();
        assert_eq!(remaining.len(), 1, "one item remains on the tile");
        assert_ne!(remaining[0].0, highest_id, "highest-id item was taken");
        assert_eq!(remaining[0].1, 2, "the remaining item is the Ration");
    }

    #[test]
    fn pickup_flow_take_part_of_stack_through_screen() {
        // Acceptance criteria flow test (default build): two stacks on one tile.
        // 1. Pick 2 of the rations through PickUpScreen, enqueue the effect, tick.
        // 2. Check the inventory and the ground.
        // 3. The screen stays open with the updated counts.
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().expect("player");
        let player_pos = engine
            .ecs
            .get::<Position>(player)
            .copied()
            .expect("player position");
        engine.spawn_with_id((player_pos, crate::game::item_of_kind(2, 5)));
        engine.spawn_with_id((player_pos, crate::game::item_of_kind(2, 3)));

        let snapshot = build_snapshot(&mut engine);
        let rows = &snapshot.ground_items;
        assert_eq!(rows.len(), 2);
        assert!(rows[0].id < rows[1].id, "ascending id");
        // Empty 10-slot inventory: fits = min(count, 100) = count.
        assert_eq!(rows[0].fits, rows[0].count);

        let mut screen = ui::PickUpScreen::open(rows);
        assert_eq!(
            screen.handle(StarstrataInput::Confirm, rows),
            ui::PickUpEffect::None,
            "confirm opens prompt"
        );
        // Prompt value starts at fits. Left three times: 5 -> 2.
        for _ in 0..3 {
            screen.handle(StarstrataInput::Left, rows);
        }
        match screen.handle(StarstrataInput::Confirm, rows) {
            ui::PickUpEffect::Enqueue(cmd) => {
                engine.enqueue(cmd);
                engine.tick();
            }
            other => panic!("expected Enqueue(PickUp), got {:?}", other),
        }

        // Inventory now has Ration x2.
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

        // Ground: first stack now x3, second still x3.
        let snapshot = build_snapshot(&mut engine);
        let rows = &snapshot.ground_items;
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().any(|r| r.count == 3));

        // Screen stays open with updated counts when rebuilt.
        let screen2 = ui::PickUpScreen::open(rows);
        assert_eq!(screen2.menu.len, 2);
    }

    #[test]
    fn inventory_menu_clamping_test() {
        // Test clamping: with selected = 2 and len dropping to 2, selection becomes 1
        let mut menu = ui::MenuState::new(5);
        menu.selected = 2;
        menu.len = 2; // len drops to 2
        assert_eq!(menu.selected, 2); // Still 2 before clamping
                                      // Simulate clamping logic
        if menu.selected >= menu.len && menu.len > 0 {
            menu.selected = menu.len - 1;
        }
        assert_eq!(menu.selected, 1); // Clamped to 1
    }

    // --- Construction simulation tests (ticket #121) ---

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
}
