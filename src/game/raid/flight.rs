//! The raiders' craft on the move ([`visitors`]), and cutting a way in.

use bevy_ecs::world::World;

use super::{raids, Stage};
use crate::game::defs::Defs;
use crate::game::grid::Grids;
use crate::game::systems::{put_down_near, settle_changed_tile};
use crate::game::visitors;
use crate::game::world::{Position, TileKind};

/// Give the crafts on their way their velocity, at `speed`: straight for
/// where they dock, or straight away from it. The flight system moves them.
pub(crate) fn steer(world: &World, grids: &mut Grids) {
    let speed = world.resource::<Defs>().threats.raid.speed;
    for raid in raids(world) {
        let away = match raid.stage {
            Stage::Coming { .. } => false,
            Stage::Away { .. } => true,
            _ => continue,
        };
        visitors::steer(grids, raid.ship, &raid.link, (away, speed));
    }
}

/// Make an airlock of the wall at `at`: the hole they cut, sealed by theirs.
pub(super) fn cut(world: &mut World, grids: &mut Grids, at: Position) {
    let Some(level) = grids.get_mut(at.grid).and_then(|g| g.level_mut(at.z)) else {
        return;
    };
    let map = &mut level.tile_map;
    if map.set_tile(at.x, at.y, TileKind::Airlock).is_err() {
        return;
    }
    let fell = settle_changed_tile(world, map, at);
    put_down_near(world, map, at, fell);
    level.atmos.notify_tile_change();
}
