//! Building an object (a reactor): a plan or a site for one stands on the
//! object's anchor tile and stands for its whole footprint
//! ([`tiles_of`]), so nothing else is planned there and it can be worked on
//! from beside any of its tiles.
//!
//! It goes up on plain floor over the whole footprint, with nobody on it;
//! what lies there is moved off. One that burns fuel starts with none.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::{defs_of, footprint, object_at, rebuild_blocked, size};
use crate::game::construction::{ConstructionSite, SiteAction};
use crate::game::defs::Defs;
use crate::game::grid::Grids;
use crate::game::pathfinding::crew_can_stand;
use crate::game::power::fuel::{fuel_def, ReactorFuel};
use crate::game::read;
use crate::game::systems::nearest_free;
use crate::game::world::{Decoration, Item, Position, TileKind, TileMap};

/// The tiles a plan or site for `action` at `at` stands for by itself: an
/// object's footprint, else `at` alone.
pub fn tiles_of(defs: &Defs, action: SiteAction, at: Position) -> Vec<Position> {
    match action {
        SiteAction::BuildObject(kind) => footprint(defs, kind, at),
        _ => vec![at],
    }
}

/// The site whose tiles take in `at`, and where it stands. The one on `at`
/// itself first.
pub fn site_over(world: &World, at: Position) -> Option<(Entity, Position)> {
    let defs = defs_of(world);
    read::with::<ConstructionSite>(world)
        .filter_map(|(e, site)| Some((e.id(), *e.get::<Position>()?, site.action)))
        .filter(|&(_, on, action)| on == at || tiles_of(defs, action, on).contains(&at))
        .map(|(e, on, _)| (e, on))
        .min_by_key(|&(_, on)| (on != at, on))
}

/// Whether someone facing the tile `faced` faces what stands or goes up at
/// `site`: that very tile, or another tile its site takes in.
pub fn faces(world: &World, faced: Position, site: Position) -> bool {
    faced == site || site_over(world, faced).is_some_and(|(_, on)| on == site)
}

/// The objects that can be built with their anchor on `at` of `map`: every
/// tile of the footprint is on the map, plain floor, and no object's.
pub(super) fn options(world: &World, map: &TileMap, at: Position) -> Vec<SiteAction> {
    let defs = defs_of(world);
    // Most tiles asked about are no floor: nothing more to look at.
    if map.tile(at.x, at.y) != Some(TileKind::Floor) {
        return Vec::new();
    }
    let kinds = defs.decorations.iter().filter(|d| d.buildable);
    kinds
        .filter(|d| fits(world, map, d.kind, at))
        .map(|d| SiteAction::BuildObject(d.kind))
        .collect()
}

fn fits(world: &World, map: &TileMap, kind: u16, at: Position) -> bool {
    let defs = defs_of(world);
    let (w, h) = size(defs, kind);
    let tiles = footprint(defs, kind, at);
    tiles.len() == usize::from(w) * usize::from(h)
        && tiles
            .iter()
            .all(|&t| map.tile(t.x, t.y) == Some(TileKind::Floor) && object_at(world, t).is_none())
}

/// Put up the object of `kind` anchored at `at`, if it still fits there:
/// the object, or `None` where it doesn't. What lay on its tiles is moved to the nearest place
/// someone can stand.
pub(crate) fn put_up(
    world: &mut World,
    grids: &mut Grids,
    kind: u16,
    at: Position,
) -> Option<Entity> {
    let level = grids.get(at.grid).and_then(|g| g.level(at.z));
    if !level.is_some_and(|l| fits(world, &l.tile_map, kind, at)) {
        return None;
    }
    let object = crate::game::spawn_with_id(world, (at, Decoration { kind }));
    if fuel_def(defs_of(world), kind).is_some() {
        world.entity_mut(object).insert(ReactorFuel(0));
    }
    rebuild_blocked(world, grids);
    move_items_off(world, grids, at);
    Some(object)
}

/// Move what lies on the tiles of the object at `at` that block walking.
fn move_items_off(world: &mut World, grids: &Grids, at: Position) {
    let Some(level) = grids.get(at.grid).and_then(|g| g.level(at.z)) else {
        return;
    };
    let defs = defs_of(world);
    let map = &level.tile_map;
    let moved: Vec<(Entity, Position)> = super::site_tiles(world, at)
        .into_iter()
        .filter(|t| level.blocked_by_object(t.x, t.y))
        .filter_map(|t| {
            let free = |x, y| crew_can_stand(defs, level, x, y);
            let (x, y) = nearest_free((map.width(), map.height()), t.xy(), free)?;
            Some((t, t.with_xy(x, y)))
        })
        .flat_map(|(from, to)| {
            read::with::<Item>(world)
                .filter(move |(e, _)| e.get::<Position>() == Some(&from))
                .map(move |(e, _)| (e.id(), to))
        })
        .collect();
    for (item, to) in moved {
        world.entity_mut(item).insert(to);
    }
}

#[cfg(test)]
mod tests;
