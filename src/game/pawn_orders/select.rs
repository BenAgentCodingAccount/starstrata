//! Who of several people should take an order.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::carry_out::{can_stand, steps_to};
use super::{OrderQueue, PawnOrder};
use crate::game::defs::Defs;
use crate::game::grid::Grids;
use crate::game::medical::is_downed;
use crate::game::people::people;
use crate::game::spacewalk::is_suited;
use crate::game::world::{Heading, Path, PersistId, Position, TileKind};

/// The first of [`closest_first`].
pub fn pick_closest_healthy(
    world: &World,
    selected: &[Entity],
    target: Position,
) -> Option<Entity> {
    closest_first(world, selected, target).first().copied()
}

/// Those of `selected` who are up (not knocked down, critical or dead) and
/// can get to `target`, the shortest walk first, equals by `PersistId`. It
/// is the walk that counts, round walls and over docks and stairs, not the
/// straight line. Searches a path each: for a click, not for every tick.
pub fn closest_first(world: &World, selected: &[Entity], target: Position) -> Vec<Entity> {
    let (defs, grids) = (world.resource::<Defs>(), world.resource::<Grids>());
    let mut found: Vec<(usize, u64, Entity)> = selected
        .iter()
        .filter(|&&who| !is_downed(world, who))
        .filter_map(|&who| {
            let id = world.get::<PersistId>(who)?.0;
            let at = *world.get::<Position>(who)?;
            Some((
                steps_to(defs, grids, at, target, is_suited(world, who))?,
                id,
                who,
            ))
        })
        .collect();
    found.sort_unstable_by_key(|&(steps, id, _)| (steps, id));
    found.into_iter().map(|(_, _, who)| who).collect()
}

/// A tile for each of `going`, a group sent to `target`, nearest first:
/// `target` itself, then the tiles around it one can walk to without leaving
/// the room (no doorways, nor what is past them), leaving out those anyone
/// else has ([`taken`]). Short of room, the rest get `target` too: people
/// can share a tile, it only looks crowded.
pub fn spread(world: &World, target: Position, going: &[Entity]) -> Vec<Position> {
    let (defs, grids) = (world.resource::<Defs>(), world.resource::<Grids>());
    let doorway = |at: Position| {
        let level = grids.get(at.grid).and_then(|g| g.level(at.z));
        let kind = level.and_then(|l| l.tile_map.tile(at.x, at.y));
        matches!(kind, Some(TileKind::Door | TileKind::Airlock))
    };
    let taken = taken(world, going);
    let mut free = Vec::with_capacity(going.len());
    let mut found = vec![target];
    let mut next = 0;
    while free.len() < going.len() && next < found.len() {
        let at = found[next];
        next += 1;
        if !taken.contains(&at) {
            free.push(at);
        }
        for (x, y) in Heading::ALL.into_iter().filter_map(|h| at.faced(h)) {
            let beside = at.with_xy(x, y);
            if !found.contains(&beside) && !doorway(beside) && can_stand(defs, grids, beside) {
                found.push(beside);
            }
        }
    }
    free.resize(going.len(), target);
    free
}

/// The tiles everyone but `going` has: where their last order sends them,
/// else where the path they are on ends, else where they are. In no fixed
/// order.
fn taken(world: &World, going: &[Entity]) -> Vec<Position> {
    people(world)
        .filter(|who| !going.contains(&who.id()))
        .filter_map(|who| {
            let last = who.get::<OrderQueue>().and_then(|q| q.orders.back());
            if let Some(&PawnOrder::Move(to)) = last {
                return Some(to);
            }
            let path_end = who.get::<Path>().and_then(|p| p.0.last());
            path_end.or_else(|| who.get::<Position>()).copied()
        })
        .collect()
}
