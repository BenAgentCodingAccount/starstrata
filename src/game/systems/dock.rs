//! Grid systems: debug boarding, docking and undocking.

use std::collections::VecDeque;

use bevy_ecs::world::World;

use crate::game::engine::DesignatedPlayer;
use crate::game::grid::Grids;
use crate::game::schedule::TickSystem;
use crate::game::systems::{nearest_walkable, person_at, push_items_off, Notice, TAKE_THE_HELM};
use crate::game::world::{Path, Piloting, PlayerCommand, Position, TileMap, WorkingOn};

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
        let Some((z, arrival)) = grids.get(target).and_then(|g| {
            let z = g.levels.base_z();
            Some((z, arrival_tile(&g.level(z)?.tile_map)?))
        }) else {
            return;
        };
        let mut entity = world.entity_mut(player);
        entity.insert(Position::new(target, arrival.0, arrival.1, z));
        let _ = entity.remove::<WorkingOn>();
        let _ = entity.remove::<Path>();
        let _ = entity.remove::<Piloting>();
    }
}

/// Dock system: runs `PlayerCommand::Dock` and `PlayerCommand::Undock` for
/// the grid the player is piloting (refused when the player is not at a
/// helm), then rebuilds every docked grid's transform
/// from its tree's root (every tick, never accumulated).
///
/// Undocking is refused while a person stands in either port tile (items
/// there are pushed out). It drops every crew path that crosses a dock, so
/// nobody tries to walk across a link that no longer exists.
///
/// First, every tick, a link whose port is gone (deconstructed, say) is
/// dropped the same way ([`crate::game::dock::drop_broken_links`]).
pub struct DockSystem;

impl TickSystem for DockSystem {
    fn run(
        &mut self,
        world: &mut World,
        grids: &mut Grids,
        _tick: u64,
        input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
        if !crate::game::dock::drop_broken_links(grids).is_empty() {
            drop_paths_across_docks(world);
        }
        let command = input_buffer.front().copied();
        if matches!(command, Some(PlayerCommand::Dock | PlayerCommand::Undock)) {
            input_buffer.pop_front();
            let player = world.get_resource::<DesignatedPlayer>().and_then(|d| d.0);
            let ship = player
                .and_then(|p| world.get::<Piloting>(p))
                .map(|p| p.grid);
            if player.is_some() && ship.is_none() {
                world.insert_resource(Notice(TAKE_THE_HELM));
            }
            if let Some(ship) = ship {
                let notice = if command == Some(PlayerCommand::Dock) {
                    match crate::game::dock::dock(grids, ship) {
                        Ok(_) => "Docked",
                        Err(why) => why,
                    }
                } else {
                    // Only a person in a port stops it sealing; items there
                    // are pushed out.
                    let mut people = Vec::new();
                    if let Some(link) = grids.docks.parent_link(ship).copied() {
                        for side in [link.parent.position(), link.child.position()] {
                            if person_at(world, side) {
                                people.push(side);
                            }
                        }
                    }
                    match crate::game::dock::undock(grids, ship, |p| people.contains(&p)) {
                        Ok(link) => {
                            for side in [link.parent.position(), link.child.position()] {
                                if let Some(level) =
                                    grids.get(side.grid).and_then(|g| g.level(side.z))
                                {
                                    push_items_off(world, side, &level.tile_map);
                                }
                            }
                            drop_paths_across_docks(world);
                            "Undocked"
                        }
                        Err(why) => why,
                    }
                };
                world.insert_resource(Notice(notice));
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
