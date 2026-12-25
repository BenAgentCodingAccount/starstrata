//! Machines that are kept stocked: what one takes is put into it from its
//! side, a whole item at a time, by whoever faces it with some
//! ([`PlayerCommand::Stock`], or E with some in the active hand). Crew fetch
//! it by themselves when one runs short
//! ([`crate::game::jobs::JobKind::Stock`]).
//!
//! What a kind takes, and when it wants more, is the kind's own business:
//! [`takes`], [`wants`] and [`put`] are the only places that ask. So far:
//! ice melters ([`crate::game::pipes::water`]).

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::activity::other;
use crate::game::defs::Defs;
use crate::game::equipment::{carried, stock};
use crate::game::grid::{Grid, Grids};
use crate::game::orders::take_commands;
use crate::game::pipes::water;
use crate::game::schedule::with_grids;
use crate::game::systems::notify;
use crate::game::workplace::{faced, level_of};
use crate::game::world::{Item, PlayerCommand, Position, TileKind};

#[cfg(test)]
mod tests;

/// The kinds that are kept stocked.
pub const STOCKED: [TileKind; 1] = [TileKind::WaterMelter];

/// How many of the item kind `item` the machine at `at` has room for.
pub fn takes(defs: &Defs, grids: &Grids, at: Position, item: u16) -> u16 {
    let Some(level) = level_of(grids, at) else {
        return 0;
    };
    match level.tile_map.tile(at.x, at.y) {
        Some(TileKind::WaterMelter) if item == defs.pipes.water.ice => {
            water::melter_room(level, &defs.pipes, at.xy())
        }
        _ => 0,
    }
}

/// What the machine at `at` of `grid` is short of: an item kind, and how
/// many.
fn wants(defs: &Defs, grid: &Grid, at: Position) -> Option<(u16, u16)> {
    let level = grid.level(at.z)?;
    let def = &defs.pipes;
    match level.tile_map.tile(at.x, at.y)? {
        TileKind::WaterMelter => {
            let short = water::melter_wants(level, &grid.pipes, def, (at.z, at.xy()));
            let room = water::melter_room(level, def, at.xy());
            (short && room > 0).then_some((def.water.ice, room))
        }
        _ => None,
    }
}

/// Every machine of the player's that is short of something, by grid,
/// level, row and column.
pub fn short(defs: &Defs, grids: &Grids) -> Vec<(Position, u16, u16)> {
    let mut out = Vec::new();
    for grid in grids.iter().filter(|g| g.owner.is_player()) {
        for (z, level) in grid.levels.iter() {
            let width = usize::from(level.tile_map.width());
            let tiles = level.tile_map.cells().0.iter().enumerate();
            for (idx, _) in tiles.filter(|(_, kind)| STOCKED.contains(kind)) {
                let (x, y) = ((idx % width) as u16, (idx / width) as u16);
                let at = Position::new(grid.id, x, y, z);
                out.extend(wants(defs, grid, at).map(|(item, n)| (at, item, n)));
            }
        }
    }
    out
}

/// `n` more of `item`, which it has room for, are in the machine at `at`.
fn put(defs: &Defs, grids: &mut Grids, at: Position, n: u16) {
    let level = grids.get_mut(at.grid).and_then(|g| g.level_mut(at.z));
    let Some(level) = level else {
        return;
    };
    if level.tile_map.tile(at.x, at.y) == Some(TileKind::WaterMelter) {
        let ml = u32::from(n) * defs.pipes.water.ice_ml;
        *level.melters.entry(at.xy()).or_insert(0) += ml;
    }
}

/// `who` stocks the machine they face from the stack `item` they carry, as
/// much as goes in. Whether any did.
pub fn stock_faced(world: &mut World, grids: &mut Grids, who: Entity, item: Entity) -> bool {
    let mut kinds = STOCKED.into_iter();
    let Some(at) = kinds.find_map(|kind| faced(world, grids, who, kind)) else {
        return false;
    };
    let Some(kind) = world.get::<Item>(item).map(|i| i.item_type_id) else {
        return false;
    };
    let room = takes(world.resource::<Defs>(), grids, at, kind);
    let mut n = 0;
    while n < room && stock::use_one(world, who, item).is_ok() {
        n += 1;
    }
    if n == 0 {
        return false;
    }
    put(world.resource::<Defs>(), grids, at, n);
    let defs = world.resource::<Defs>();
    let tile = level_of(grids, at).and_then(|l| l.tile_map.tile(at.x, at.y));
    let name = tile.map_or("machine".to_string(), |t| defs.tile(t).name.clone());
    let what = defs.item_name(kind).to_string();
    other::refuelled(world, who, &name, n, &what);
    notify(world, who, "Put in");
    true
}

/// Carries out [`PlayerCommand::Stock`], with the other uses of what is
/// ahead.
pub fn stock_system(world: &mut World) {
    let orders = take_commands(world, |c| matches!(c, PlayerCommand::Stock { .. }));
    for order in orders {
        let PlayerCommand::Stock { item } = order.command else {
            continue;
        };
        let who = order.actor;
        let Some(stack) = carried::find_by_id(world, who, item) else {
            continue;
        };
        with_grids(world, |world, grids| {
            stock_faced(world, grids, who, stack.item);
        });
    }
}
