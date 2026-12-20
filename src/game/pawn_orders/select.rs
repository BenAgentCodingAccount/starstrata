//! Who of several people should take an order.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::carry_out::steps_to;
use crate::game::defs::Defs;
use crate::game::grid::Grids;
use crate::game::medical::is_downed;
use crate::game::world::{PersistId, Position};

/// The one of `selected` with the shortest walk to `target`, of those who
/// are up (not knocked down, critical or dead) and can get there: the lowest
/// `PersistId` of equals. It is the walk that counts, round walls and over
/// docks and stairs, not the straight line. Searches a path each: for a
/// click, not for every tick.
pub fn pick_closest_healthy(
    world: &World,
    selected: &[Entity],
    target: Position,
) -> Option<Entity> {
    let (defs, grids) = (world.resource::<Defs>(), world.resource::<Grids>());
    selected
        .iter()
        .filter(|&&who| !is_downed(world, who))
        .filter_map(|&who| {
            let id = world.get::<PersistId>(who)?.0;
            let at = *world.get::<Position>(who)?;
            Some((steps_to(defs, grids, at, target)?, id, who))
        })
        .min_by_key(|&(steps, id, _)| (steps, id))
        .map(|(_, _, who)| who)
}
