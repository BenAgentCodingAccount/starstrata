//! Whether the player's side has a tile in sight.

use bevy_ecs::world::World;

use crate::game::ai::foes::{everyone, sees};
use crate::game::defs::Defs;
use crate::game::grid::Grids;
use crate::game::medical::is_downed;
use crate::game::sight::in_sight_across;
use crate::game::world::{Position, TileKind};

/// Whether one of the player's people, on their feet, or a turret of
/// theirs with power sees `at`.
pub(super) fn seen(world: &World, grids: &Grids, at: Position) -> bool {
    let defs = world.resource::<Defs>();
    let range = defs.handling.ai.sight_tiles;
    let by_someone = everyone(world)
        .iter()
        .filter(|p| p.side.is_player() && !is_downed(world, p.who))
        .any(|p| sees(defs, grids, p.at, at, range));
    by_someone || by_turret(defs, grids, at)
}

fn by_turret(defs: &Defs, grids: &Grids, at: Position) -> bool {
    let range = i64::from(defs.turret().range_tiles);
    grids.iter().filter(|g| g.owner.is_player()).any(|grid| {
        grid.levels.iter().any(|(z, level)| {
            let turret =
                |&&(x, y): &&(u16, u16)| level.tile_map.tile(x, y) == Some(TileKind::LaserTurret);
            level.power.powered.iter().filter(turret).any(|&(x, y)| {
                let from = Position::new(grid.id, x, y, z);
                let near = crate::game::ai::offset(grids, from, at).is_some_and(|(dx, dy)| {
                    let reach = range * crate::game::grid::TRANSFORM_UNITS_PER_TILE;
                    dx.abs() <= reach && dy.abs() <= reach
                });
                near && in_sight_across(defs, grids, from, at)
            })
        })
    })
}
