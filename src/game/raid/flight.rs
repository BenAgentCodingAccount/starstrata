//! The raiders' craft on the move ([`visitors`]).

use bevy_ecs::world::World;

use super::{raids, EntryMode, Raid, Stage};
use crate::game::defs::Defs;
use crate::game::grid::Grids;
use crate::game::visitors::{self, Course};

/// How many tiles off the hull the craft of `raid` stops first: 0 to dock.
pub(super) fn standoff(world: &World, raid: &Raid) -> u16 {
    match raid.mode {
        EntryMode::Dock => 0,
        EntryMode::EvaBoard => world.resource::<Defs>().threats.raid.eva_standoff_tiles,
    }
}

/// Give the crafts on their way their velocity, at `speed`: straight for
/// where they dock or wait, or straight away from it. The flight system moves
/// them.
pub(crate) fn steer(world: &World, grids: &mut Grids) {
    let speed = world.resource::<Defs>().threats.raid.speed;
    for raid in raids(world) {
        let waits = raid.mode == EntryMode::EvaBoard;
        let course = match raid.stage {
            Stage::Coming { .. } => Course::To(standoff(world, raid)),
            Stage::Crossing { .. } | Stage::Breaching { .. } | Stage::Aboard { .. } if waits => {
                Course::To(standoff(world, raid))
            }
            Stage::Fetching { .. } => Course::To(0),
            Stage::Away { .. } => Course::Away,
            _ => continue,
        };
        visitors::steer(grids, raid.ship, &raid.link, (course, speed));
    }
}
