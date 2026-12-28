//! Going after an enemy as ordered: walking to where they are in sight. The
//! shooting is the combat AI's ([`crate::game::ai::combat`]), which keeps to
//! the one they were sent after ([`target_of`]).

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::{path_to, OrderQueue, PawnOrder};
use crate::game::ai::foes::{sees, sight_of};
use crate::game::allegiance::are_hostile;
use crate::game::defence::is_armed;
use crate::game::defs::Defs;
use crate::game::grid::Grids;
use crate::game::medical::is_downed;
use crate::game::persist_index::by_id;
use crate::game::routine::REPLAN_DELAY_TICKS;
use crate::game::schedule::TickCount;
use crate::game::world::{Path, PersistId, Piloting, Position, WorkingOn};

/// Whom `who` is ordered to attack now, by `PersistId`.
pub(crate) fn target_of(world: &World, who: Entity) -> Option<u64> {
    match world.get::<OrderQueue>(who)?.orders.front()? {
        PawnOrder::Attack { who, .. } => Some(*who),
        _ => None,
    }
}

/// Whether `who` has a gun to shoot the enemy `foe` with, who still stands.
pub(super) fn can_attack(world: &World, who: Entity, foe: u64) -> bool {
    let Some(foe) = by_id(world, foe) else {
        return false;
    };
    are_hostile(world, who, foe) && !is_downed(world, foe) && is_armed(world, who)
}

/// A tick of `who` going after `foe`: with them in sight the combat AI sees
/// to it, else on to where they are. False once it is over: they are down
/// or gone, or `who` has nothing left to shoot, or no way there.
pub(super) fn pursue(world: &mut World, grids: &Grids, who: Entity, foe: u64) -> bool {
    if !can_attack(world, who, foe) {
        return false;
    }
    let to = by_id(world, foe).and_then(|f| world.get::<Position>(f).copied());
    let (Some(&here), Some(to)) = (world.get::<Position>(who), to) else {
        return false;
    };
    let defs = world.resource::<Defs>();
    if sees(defs, grids, here, to, sight_of(world, who)) {
        return true;
    }
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    let id = world.get::<PersistId>(who).map_or(0, |p| p.0);
    let still = world.get::<Path>(who).is_none_or(|p| p.0.is_empty());
    // They move: planned again now and then.
    if !still && !(tick + id).is_multiple_of(u64::from(REPLAN_DELAY_TICKS)) {
        return true;
    }
    let Some(way) = path_to(defs, grids, here, to, false) else {
        return false;
    };
    let mut person = world.entity_mut(who);
    person.remove::<(WorkingOn, Piloting)>().insert(Path(way));
    true
}
