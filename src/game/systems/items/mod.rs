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
mod tests;
