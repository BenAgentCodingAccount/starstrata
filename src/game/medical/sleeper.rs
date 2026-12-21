//! The sleeper (`docs/design/medical.md`, decision 18): while it has
//! power it keeps whoever lies in it stable (a critical body gets no
//! worse, as inaprovaline does), and someone beside it can inject the
//! occupant with one of a few reagents (`medical.ron`'s `sleeper`), a
//! dose at a time, never past `most` in the blood.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::{lying_on, Body, Reagent};
use crate::game::defs::Defs;
use crate::game::equipment::outside::in_reach;
use crate::game::grid::Grids;
use crate::game::world::{Position, TileKind};

/// Why an injection did nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SleeperRefusal {
    /// Not a sleeper, or out of reach.
    NoSleeper,
    /// It has no power.
    Unpowered,
    /// Nobody lies in it.
    Empty,
    /// The one in it is dead.
    Dead,
    /// The sleeper doesn't hold that reagent.
    NotStocked,
    /// The occupant already has as much as the sleeper gives.
    Full,
}

/// Whether the tile at `at` is a sleeper with power.
fn powered_sleeper(grids: &Grids, at: Position) -> Result<(), SleeperRefusal> {
    let level = grids
        .get(at.grid)
        .and_then(|g| g.level(at.z))
        .ok_or(SleeperRefusal::NoSleeper)?;
    if level.tile_map.tile(at.x, at.y) != Some(TileKind::Sleeper) {
        return Err(SleeperRefusal::NoSleeper);
    }
    let powered = level.power.powered.binary_search(&(at.x, at.y)).is_ok();
    powered.then_some(()).ok_or(SleeperRefusal::Unpowered)
}

/// Whether `who` lies in a sleeper with power (it keeps them stable).
pub fn holds(world: &World, grids: &Grids, who: Entity) -> bool {
    let Some(&at) = world.get::<Position>(who) else {
        return false;
    };
    powered_sleeper(grids, at).is_ok() && lying_on(world, at) == Some(who)
}

/// `who` has the sleeper at `at` (within their reach) inject its
/// occupant with a dose of `reagent`, up to `most` in their blood.
pub fn inject(
    world: &mut World,
    grids: &Grids,
    who: Entity,
    at: Position,
    reagent: Reagent,
) -> Result<(), SleeperRefusal> {
    if !in_reach(world, who, &at) {
        return Err(SleeperRefusal::NoSleeper);
    }
    powered_sleeper(grids, at)?;
    let occupant = lying_on(world, at).ok_or(SleeperRefusal::Empty)?;
    let def = world.resource::<Defs>().medical.sleeper.clone();
    if !def.reagents.contains(&reagent) {
        return Err(SleeperRefusal::NotStocked);
    }
    let mut body = world
        .get_mut::<Body>(occupant)
        .ok_or(SleeperRefusal::Empty)?;
    if body.dead {
        return Err(SleeperRefusal::Dead);
    }
    let room = def.most.saturating_sub(body.reagents.get(reagent));
    let dose = def.dose.min(room);
    if dose == 0 {
        return Err(SleeperRefusal::Full);
    }
    body.reagents.add(reagent, dose);
    Ok(())
}
