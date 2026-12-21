//! The unarmed getting out of their enemies' sight: to the nearest tile
//! none of the enemies they see can see, the same search as getting out
//! of bad air (`crate::game::systems::crew::flee`).

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::foes::{sees, Fighter};
use crate::game::defs::Defs;
use crate::game::grid::Grids;
use crate::game::pathfinding::find_nearest_across;
use crate::game::systems::flee::{may_search, wait_to_search, FLEE_RETRY_TICKS, FLEE_SEARCH_NODES};
use crate::game::world::{Path, Position};

/// `who` heads out of sight of `seen`: they keep a way that already ends
/// out of sight, else search (after their wait) for the nearest tile none
/// of `seen` can see. With none in reach they stay and wait to search
/// again.
pub fn hide(world: &mut World, grids: &Grids, who: Entity, seen: &[Fighter]) {
    let defs = world.resource::<Defs>();
    let range = defs.handling.ai.sight_tiles;
    let hidden = |p: Position| !seen.iter().any(|f| sees(defs, grids, f.at, p, range));
    let path = world
        .get::<Path>(who)
        .map(|p| p.0.clone())
        .unwrap_or_default();
    if path.last().is_some_and(|&end| hidden(end)) {
        return;
    }
    let Some(&here) = world.get::<Position>(who) else {
        return;
    };
    if !may_search(world, who) {
        return;
    }
    let defs = world.resource::<Defs>();
    let hidden = |p: Position| !seen.iter().any(|f| sees(defs, grids, f.at, p, range));
    let way = find_nearest_across(grids, defs, here, FLEE_SEARCH_NODES, hidden);
    let found = way.filter(|w| !w.is_empty());
    let none = found.is_none();
    if let Some(mut path) = world.get_mut::<Path>(who) {
        path.0 = found.unwrap_or_default();
    }
    if none {
        wait_to_search(world, who, FLEE_RETRY_TICKS);
    }
}
