//! Grid systems: debug boarding, docking and undocking.

use std::collections::VecDeque;

use bevy_ecs::world::World;

use crate::game::engine::DesignatedPlayer;
use crate::game::grid::Grids;
use crate::game::schedule::TickSystem;
use crate::game::systems::nearest_walkable;
use crate::game::world::{Path, PlayerCommand, Position, TileMap, WorkingOn};

/// Debug boarding: moves the player onto the next grid when a
/// `DebugBoardNextGrid` command is at the front of the queue.
pub struct BoardSystem;

impl TickSystem for BoardSystem {
    fn run(
        &mut self,
        world: &mut World,
        grids: &mut Grids,
        _tick: u64,
        input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
        if input_buffer.front() != Some(&PlayerCommand::DebugBoardNextGrid) {
            return;
        }
        input_buffer.pop_front();
        let Some(player) = world.get_resource::<DesignatedPlayer>().and_then(|d| d.0) else {
            return;
        };
        let Some(here) = world.get::<Position>(player).copied() else {
            return;
        };
        let target = grids
            .iter()
            .map(|g| g.id)
            .find(|id| *id > here.grid)
            .unwrap_or_else(|| grids.primary().id);
        if target == here.grid {
            return;
        }
        let Some(arrival) = grids.get(target).and_then(|g| arrival_tile(&g.tile_map)) else {
            return;
        };
        let mut entity = world.entity_mut(player);
        entity.insert(Position::new(target, arrival.0, arrival.1));
        let _ = entity.remove::<WorkingOn>();
        let _ = entity.remove::<Path>();
    }
}

/// What the last Dock or Undock command did, for the player to read: a
/// presentation resource, not saved or hashed. Taken by
/// [`GameEngine::take_dock_notice`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, bevy_ecs::system::Resource)]
pub struct DockNotice(pub &'static str);

/// Dock system: runs `PlayerCommand::Dock` and `PlayerCommand::Undock` for
/// the grid the player is on, then rebuilds every docked grid's transform
/// from its tree's root (every tick, never accumulated).
///
/// Undocking is refused while anything stands in either port tile. It drops
/// every crew path that crosses a dock, so nobody tries to walk across a
/// link that no longer exists.
pub struct DockSystem;

impl TickSystem for DockSystem {
    fn run(
        &mut self,
        world: &mut World,
        grids: &mut Grids,
        _tick: u64,
        input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
        let command = input_buffer.front().copied();
        if matches!(command, Some(PlayerCommand::Dock | PlayerCommand::Undock)) {
            input_buffer.pop_front();
            let ship = world
                .get_resource::<DesignatedPlayer>()
                .and_then(|d| d.0)
                .and_then(|p| world.get::<Position>(p))
                .map(|p| p.grid);
            if let Some(ship) = ship {
                let notice = if command == Some(PlayerCommand::Dock) {
                    match crate::game::dock::dock(grids, ship) {
                        Ok(_) => "Docked",
                        Err(why) => why,
                    }
                } else {
                    let occupied: std::collections::HashSet<Position> =
                        world.query::<&Position>().iter(world).copied().collect();
                    match crate::game::dock::undock(grids, ship, |p| occupied.contains(&p)) {
                        Ok(_) => {
                            drop_paths_across_docks(world);
                            "Undocked"
                        }
                        Err(why) => why,
                    }
                };
                world.insert_resource(DockNotice(notice));
            }
        }
        crate::game::dock::update_transforms(grids);
    }
}

/// Clear every path that steps from one grid to another.
fn drop_paths_across_docks(world: &mut World) {
    let mut query = world.query::<(&Position, &mut Path)>();
    for (pos, mut path) in query.iter_mut(world) {
        let mut grid = pos.grid;
        let crosses = path.0.iter().any(|s| {
            let changed = s.grid != grid;
            grid = s.grid;
            changed
        });
        if crosses {
            path.0.clear();
        }
    }
}

/// Where someone boarding a grid arrives: its centre tile if walkable,
/// otherwise the nearest walkable tile to it.
fn arrival_tile(tile_map: &TileMap) -> Option<(u16, u16)> {
    let (cx, cy) = (tile_map.width() / 2, tile_map.height() / 2);
    if !tile_map.is_blocked(cx, cy) {
        return Some((cx, cy));
    }
    nearest_walkable(tile_map, cx, cy)
}
