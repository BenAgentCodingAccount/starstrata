//! What is ordered from a ship's helm: its modules on or off, auto-mining,
//! and rock marked to be mined. A mark is on the rock, so every ship's
//! modules go by it.

use bevy_ecs::world::World;

use crate::game::defs::Defs;
use crate::game::grid::Grids;
use crate::game::orders::{take_commands, ActorCommand};
use crate::game::systems::{notify, TAKE_THE_HELM};
use crate::game::world::{Piloting, PlayerCommand, Position};

/// This tick's orders about mining.
pub(super) fn take(world: &mut World) -> Vec<ActorCommand> {
    take_commands(world, |c| {
        matches!(
            c,
            PlayerCommand::SetMining { .. }
                | PlayerCommand::SetAutoMine { .. }
                | PlayerCommand::MarkRock { .. }
        )
    })
}

/// Carry `order` out, if who gave it is at a helm, and tell them.
pub(super) fn obey(world: &mut World, grids: &mut Grids, order: ActorCommand) {
    let ship = world.get::<Piloting>(order.actor).map(|p| p.grid);
    let Some(ship) = ship.and_then(|id| grids.get_mut(id)) else {
        notify(world, order.actor, TAKE_THE_HELM);
        return;
    };
    let says = match order.command {
        PlayerCommand::SetMining { on } => {
            ship.mining_on = on;
            Some(if on {
                "Mining mode on"
            } else {
                "Mining mode off"
            })
        }
        PlayerCommand::SetAutoMine { on } => {
            ship.auto_mine = on;
            Some(match on {
                true => "Auto-mine on",
                false => "Auto-mine off: only marked rock is mined",
            })
        }
        PlayerCommand::MarkRock { at, on } => {
            let sector = ship.sector;
            (!mark(world.resource(), grids, sector, at, on)).then_some("There is no rock there")
        }
        _ => None,
    };
    if let Some(says) = says {
        notify(world, order.actor, says);
    }
}

/// Mark the rock at `at` to be mined, or no longer; whether there is any.
fn mark(
    defs: &Defs,
    grids: &mut Grids,
    sector: crate::game::sector::SectorId,
    at: Position,
    on: bool,
) -> bool {
    let grid = grids.get_mut(at.grid).filter(|g| g.sector == sector);
    let Some(level) = grid.and_then(|g| g.level_mut(at.z)) else {
        return false;
    };
    let map = &mut level.tile_map;
    let rock = map.tile(at.x, at.y).is_some_and(|k| defs.is_ore_rock(k));
    if rock {
        map.mark(at.x, at.y, on);
    }
    rock
}
