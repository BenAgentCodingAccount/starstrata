//! Looking for an enemy that got away: whoever patrols goes to the nearest
//! place to where it was last seen that nobody has looked at yet, on foot, so
//! room by room outwards, and several of them share the rooms out. A place
//! counts as looked at when it is in sight of a stop, close by.

use bevy_ecs::world::World;

use super::{set_path, Encounter, Search};
use crate::game::ai::foes::{sees, Fighter};
use crate::game::defs::Defs;
use crate::game::grid::Grids;
use crate::game::pathfinding::find_nearest_across;
use crate::game::pawn_orders::path_to;
use crate::game::read;
use crate::game::systems::flee::FLEE_SEARCH_NODES;
use crate::game::world::{Path, Position};

/// How many places the search for the next stop looks at: enough for a good
/// two minutes' walk, however big the station.
const NODES: usize = 4 * FLEE_SEARCH_NODES;

/// `me` walks on to the stop they chose, or chooses the next, going by where
/// the enemy was last seen (`from`).
pub(super) fn walk(world: &mut World, grids: &Grids, me: &Fighter, from: Position) {
    if world.get::<Path>(me.who).is_some_and(|p| !p.0.is_empty()) {
        return;
    }
    match next_stop(world, grids, me, from) {
        Some((stop, way)) => {
            set_path(world, me.who, way);
            if let Some(mut encounter) = world.get_mut::<Encounter>(me.who) {
                encounter.looked.push(stop);
            }
        }
        // Nothing left to look at.
        None => super::set_search(world, me.who, Search::Over),
    }
}

fn next_stop(
    world: &World,
    grids: &Grids,
    me: &Fighter,
    from: Position,
) -> Option<(Position, Vec<Position>)> {
    let defs = world.resource::<Defs>();
    let looked: Vec<Position> = read::with::<Encounter>(world)
        .flat_map(|(_, e)| e.looked.iter().copied())
        .collect();
    let range = defs.morale.patrol_sight;
    let is_ours =
        |p: Position| p.grid == from.grid || grids.get(p.grid).is_some_and(|g| g.owner.is_player());
    let is_new =
        |p: Position| is_ours(p) && !looked.iter().any(|&stop| sees(defs, grids, stop, p, range));
    let way = find_nearest_across(grids, defs, from, NODES, is_new)?;
    let stop = way.last().copied().unwrap_or(from);
    Some((stop, path_to(defs, grids, me.at, stop, false)?))
}
