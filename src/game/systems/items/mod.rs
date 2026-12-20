//! The item system: the player's pick-up, drop, move and swap-hands
//! commands, resolved through the shared equipment rules
//! ([`crate::game::equipment::rules`]), so crew can use the same rules.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::engine::DesignatedPlayer;
use crate::game::equipment::carried::find_by_id;
use crate::game::equipment::{outside, rules};
use crate::game::schedule::with_grids_and_commands;
use crate::game::world::{Heading, Item, PersistId, PlayerCommand, Position};

/// Item system: processes the designated player's `PickUp`, `Drop`,
/// `MoveItem` and `SwapHands` commands.
///
/// - `PickUp { item, count }`: the ground item with `PersistId` `item` in
///   reach (on the player's tile or one of the three in front on the
///   player's grid and level, [`Heading::reaches`]) goes into the hands
///   or worn storage ([`rules::pick_up`]).
/// - `Drop { item, count }`: the carried item drops at the player's feet
///   ([`rules::drop_item`]).
/// - `MoveItem { item, count, to }`: the carried item, or one inside a
///   container in reach (a box on the floor, a storage unit:
///   [`crate::game::equipment::outside`]), moves ([`rules::move_item`]).
/// - `SwapHands`: [`rules::swap_hands`].
///
/// A refused command (a wrong id, no room, a slot that does not take it)
/// changes nothing.
pub fn item_system(world: &mut World) {
    with_grids_and_commands(world, |world, _grids, input_buffer| {
        let command = match input_buffer.pop_front() {
            Some(
                cmd @ (PlayerCommand::PickUp { .. }
                | PlayerCommand::Drop { .. }
                | PlayerCommand::MoveItem { .. }
                | PlayerCommand::SwapHands),
            ) => cmd,
            Some(other) => {
                input_buffer.push_front(other);
                return;
            }
            None => return,
        };
        let Some(player) = world.get_resource::<DesignatedPlayer>().and_then(|d| d.0) else {
            return;
        };
        resolve(world, player, command);
    });
}

/// Carry out one item command for `player`; refusals are dropped.
fn resolve(world: &mut World, player: Entity, command: PlayerCommand) {
    let carried = |world: &World, id: u64| find_by_id(world, player, id).map(|c| c.item);
    match command {
        PlayerCommand::PickUp { item, count } => {
            if let Some(entity) = ground_item_in_reach(world, player, item) {
                let _ = rules::pick_up(world, player, entity, count);
            }
        }
        PlayerCommand::Drop { item, count } => {
            if let Some(entity) = carried(world, item) {
                let _ = rules::drop_item(world, player, entity, count);
            }
        }
        PlayerCommand::MoveItem { item, count, to } => {
            let entity = carried(world, item)
                .or_else(|| outside::find_by_id(world, player, item).map(|c| c.item));
            if let Some(entity) = entity {
                let _ = rules::move_item(world, player, entity, count, to);
            }
        }
        PlayerCommand::SwapHands => {
            let _ = rules::swap_hands(world, player);
        }
        PlayerCommand::Move(_)
        | PlayerCommand::Operate { .. }
        | PlayerCommand::SleeperInject { .. }
        | PlayerCommand::HangIv { .. }
        | PlayerCommand::HookIv { .. }
        | PlayerCommand::Rest { .. }
        | PlayerCommand::Pull { .. }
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
        | PlayerCommand::Climb { .. }
        | PlayerCommand::ToggleInternals
        | PlayerCommand::DebugHurt { .. }
        | PlayerCommand::DebugHeal
        | PlayerCommand::Treat { .. }
        | PlayerCommand::TransferReagents { .. }
        | PlayerCommand::Fire { .. }
        | PlayerCommand::Wield
        | PlayerCommand::LoadAmmo { .. }
        | PlayerCommand::Unload { .. }
        | PlayerCommand::Reload => {}
    }
}

/// The ground item with `PersistId` `id` within `player`'s reach: on their
/// tile or one of the three in front, on their grid and level.
fn ground_item_in_reach(world: &mut World, player: Entity, id: u64) -> Option<Entity> {
    let at = world.get::<Position>(player).copied()?;
    let facing = world.get::<Heading>(player).copied().unwrap_or_default();
    let in_reach = |pos: &Position| {
        let dx = i32::from(pos.x) - i32::from(at.x);
        let dy = i32::from(pos.y) - i32::from(at.y);
        pos.grid == at.grid
            && pos.z == at.z
            && dx.abs() <= 1
            && dy.abs() <= 1
            && facing.reaches(dx as i8, dy as i8)
    };
    let mut query = world.query::<(Entity, &Position, &PersistId, &Item)>();
    query
        .iter(world)
        .find(|(_, pos, pid, _)| pid.0 == id && in_reach(pos))
        .map(|(entity, ..)| entity)
}

#[cfg(test)]
mod tests;
