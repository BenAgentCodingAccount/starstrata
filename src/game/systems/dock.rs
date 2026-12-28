//! Grid systems: debug boarding, docking and undocking.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::activity::other::docked;
use crate::game::grid::{GridId, Grids};
use crate::game::orders::take_commands;
use crate::game::schedule::with_grids;
use crate::game::spacewalk::drift::Drifting;
use crate::game::systems::{nearest_walkable, notify, person_at, push_items_off, TAKE_THE_HELM};
use crate::game::world::{Path, Piloting, PlayerCommand, Position, TileMap, WorkingOn};

/// Debug boarding: moves the actor of a `DebugBoardNextGrid` command onto
/// the next grid.
pub fn board_system(world: &mut World) {
    for order in take_commands(world, |c| *c == PlayerCommand::DebugBoardNextGrid) {
        with_grids(world, |world, grids| board(world, grids, order.actor));
    }
}

/// Put `player` on the next grid with somewhere to stand (an asteroid has
/// nowhere).
fn board(world: &mut World, grids: &Grids, player: Entity) {
    let adrift = world.get::<Drifting>(player);
    let left = adrift.and_then(|d| d.left_grid).map(|(id, _)| id);
    let here = world.get::<Position>(player).map(|p| p.grid);
    let Some(here) = here.or(left) else {
        return;
    };
    // The grids after this one, then round from the first.
    let after = grids.iter().filter(|g| g.id > here);
    let before = grids.iter().filter(|g| g.id < here);
    let Some((target, z, arrival)) = after.chain(before).find_map(|g| {
        let z = g.levels.base_z();
        Some((g.id, z, arrival_tile(&g.level(z)?.tile_map)?))
    }) else {
        return;
    };
    let mut entity = world.entity_mut(player);
    entity.insert(Position::new(target, arrival.0, arrival.1, z));
    let _ = entity.remove::<(WorkingOn, Drifting)>();
    let _ = entity.remove::<Path>();
    let _ = entity.remove::<Piloting>();
}

/// Dock system: runs `PlayerCommand::Dock` and `PlayerCommand::Undock` for
/// the grid its actor is piloting (refused when they are not at a helm),
/// then rebuilds every docked grid's transform from its tree's root (every
/// tick, never accumulated).
///
/// Undocking is refused while a person stands in either port tile (items
/// there are pushed out). It drops every crew path that crosses a dock, so
/// nobody tries to walk across a link that no longer exists.
///
/// First, every tick, a link whose port is gone (deconstructed, say) is
/// dropped the same way ([`crate::game::dock::drop_broken_links`]).
pub fn dock_system(world: &mut World) {
    let orders = take_commands(world, |c| {
        matches!(c, PlayerCommand::Dock | PlayerCommand::Undock)
    });
    with_grids(world, |world, grids| {
        if !crate::game::dock::drop_broken_links(grids).is_empty() {
            drop_paths_across_docks(world);
        }
        for order in orders {
            let notice = match world.get::<Piloting>(order.actor).map(|p| p.grid) {
                None => TAKE_THE_HELM,
                Some(ship) if order.command == PlayerCommand::Dock => {
                    match crate::game::dock::dock(grids, ship) {
                        Ok(_) => {
                            let with = grids.docks.parent_link(ship).map(|l| l.parent.grid);
                            if let Some(with) = with {
                                docked(world, grids, order.actor, ship, with, true);
                            }
                            "Docked"
                        }
                        Err(why) => why,
                    }
                }
                Some(ship) if grids.get(ship).is_some_and(|g| g.unfinished) => {
                    crate::game::shipyard::NOT_LAUNCHED
                }
                Some(ship) if grids.sector_of(ship).is_under_way() => {
                    crate::game::sector::UNDER_WAY
                }
                Some(ship) => {
                    let with = grids.docks.parent_link(ship).map(|l| l.parent.grid);
                    let done = undock_ship(world, grids, ship);
                    if let (Some(with), UNDOCKED) = (with, done) {
                        docked(world, grids, order.actor, ship, with, false);
                    }
                    done
                }
            };
            notify(world, order.actor, notice);
        }
        crate::game::dock::update_transforms(grids);
    });
}

/// What the player is told when a ship undocks.
const UNDOCKED: &str = "Undocked";

/// Undock `ship` from its parent; says how it went.
pub(crate) fn undock_ship(world: &mut World, grids: &mut Grids, ship: GridId) -> &'static str {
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
                if let Some(level) = grids.get(side.grid).and_then(|g| g.level(side.z)) {
                    push_items_off(world, side, &level.tile_map);
                }
            }
            drop_paths_across_docks(world);
            UNDOCKED
        }
        Err(why) => why,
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
