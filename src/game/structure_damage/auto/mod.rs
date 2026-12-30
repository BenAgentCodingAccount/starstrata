//! Mending planned when a tile is hit: on the player's grid, while someone
//! alive is there to see it, a damaged tile gets a repair blueprint and a
//! broken one a blueprint to repair its wreck or build it again
//! ([`crate::game::blueprint`], `auto` set, so crew see to it unasked).
//!
//! Only a hit plans anything: nothing looks for harm or gaps otherwise, so
//! a cancelled blueprint stays cancelled until the tile is hit again. A
//! site, or a blueprint the player placed, is left alone; an automatic one
//! for what the tile no longer needs (a repair priced for lighter damage)
//! is replaced. A tile that breaks loses every blueprint on it first, as it
//! loses its site.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::TileHit;
use crate::game::blueprint::{cancel_blueprint, choose, place_blueprint, Blueprint};
use crate::game::building::MadeOf;
use crate::game::construction::{ConstructionSite, SiteAction};
use crate::game::defs::{Defs, MaterialId};
use crate::game::fabricator::Pick;
use crate::game::grid::{GridId, Grids};
use crate::game::medical::Body;
use crate::game::objects::site_tiles;
use crate::game::people::people;
use crate::game::read;
use crate::game::repair::Repair;
use crate::game::world::{Position, TileShape};

/// `hit` happened to the tile at `at`, which was of `material` and `made`,
/// in `shape`, before it: plan its mending. What is built again takes the
/// same metal and shape.
pub(super) fn plan_mending(
    world: &mut World,
    grids: &Grids,
    at: Position,
    hit: TileHit,
    (material, made, shape): (Option<MaterialId>, Option<MadeOf>, Option<TileShape>),
) {
    if !matches!(hit, TileHit::Damaged { .. } | TileHit::Broken { .. }) {
        return;
    }
    let players = grids.get(at.grid).is_some_and(|g| g.owner.is_player());
    if !players || !player_observes_grid(world, at.grid) {
        return;
    }
    if matches!(hit, TileHit::Broken { .. }) {
        for bp in blueprints_on(world, &[at]) {
            cancel_blueprint(world, bp);
        }
    }
    let Some(action) = wanted(world, grids, at, hit, material) else {
        return;
    };
    let action = match action.is_build() {
        true => action.in_shape(world.resource::<Defs>(), shape),
        false => action,
    };
    let tiles = site_tiles(world, at);
    if read::with::<ConstructionSite>(world)
        .any(|(e, _)| e.get::<Position>().is_some_and(|p| tiles.contains(p)))
    {
        return;
    }
    for bp in blueprints_on(world, &tiles) {
        let stale = world
            .get::<Blueprint>(bp)
            .is_some_and(|b| b.auto && b.action != action);
        if !stale {
            return;
        }
        cancel_blueprint(world, bp);
    }
    let planned = place_blueprint(world, grids, at, action, true);
    if let Some((bp, made)) = planned.zip(made).filter(|_| action.is_build()) {
        let needs = world.get::<Blueprint>(bp).map_or(&[][..], |b| &b.needs);
        let of = needs.iter().map(|n| Pick::Any(made.ware(n.of).item));
        let picks: Vec<Pick> = of.collect();
        choose(world, grids, bp, (&picks, &[]));
    }
}

/// Whether anyone alive is on `grid` to see what happens to it.
pub fn player_observes_grid(world: &World, grid: GridId) -> bool {
    people(world).any(|e| {
        e.get::<Position>().is_some_and(|p| p.grid == grid)
            && !e.get::<Body>().is_some_and(|b| b.dead)
    })
}

/// What mends the tile at `at` after `hit`: its repair, or for a tile
/// broken away with no wreck, building it again (of its material, if it
/// had one).
fn wanted(
    world: &World,
    grids: &Grids,
    at: Position,
    hit: TileHit,
    material: Option<MaterialId>,
) -> Option<SiteAction> {
    let map = &grids.get(at.grid)?.level(at.z)?.tile_map;
    let defs = world.resource::<Defs>();
    match hit {
        TileHit::Broken { was } if map.wreck(at.x, at.y).is_none() => {
            let of_it = material.filter(|&m| defs.material(m).is_some_and(|d| d.of == was));
            match of_it {
                Some(m) => Some(SiteAction::BuildMaterial(m)),
                None => defs.structure_becoming(was).map(SiteAction::Build),
            }
        }
        _ => Repair::needed_at(defs, map, at.x, at.y).map(SiteAction::Repair),
    }
}

/// The blueprints on any of `tiles`, in `PersistId` order.
pub(crate) fn blueprints_on(world: &World, tiles: &[Position]) -> Vec<Entity> {
    let mut found: Vec<(u64, Entity)> = read::with::<Blueprint>(world)
        .filter(|(e, _)| e.get::<Position>().is_some_and(|p| tiles.contains(p)))
        .filter_map(|(e, _)| Some((e.get::<crate::game::world::PersistId>()?.0, e.id())))
        .collect();
    found.sort_unstable_by_key(|&(id, _)| id);
    found.into_iter().map(|(_, e)| e).collect()
}

#[cfg(test)]
mod tests;
