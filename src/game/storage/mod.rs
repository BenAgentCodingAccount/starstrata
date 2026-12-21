//! Storage units: every tile of a kind with `storage` in `tiles.ron` (the
//! Storage tile, the recharger) has one hidden container, a [`StorageUnit`] entity on
//! that tile. What it holds is in its `Contents`, not on the floor; the
//! equipment rules move items in and out ([`crate::game::equipment`]).
//!
//! A unit is made with its tile and goes with it:
//!
//! - a scene builder calls [`spawn_units`] once its tiles are set (the
//!   demo scene does, at the end);
//! - finishing a build or a deconstruct calls [`sync_tile`] for the tile:
//!   a new Storage tile gets a unit, and a tile that stops being one drops
//!   what its unit held on the tile and loses the unit.
//!
//! Saves keep the units, so loading needs neither, only [`note_kinds`].

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::defs::{Defs, TileDef};
use crate::game::equipment::{Contents, StorageUnit};
use crate::game::grid::Grids;
use crate::game::read;
use crate::game::spawn_with_id;
use crate::game::world::{Position, TileKind};

pub mod stockpile;

/// Whether a tile of `kind` has a storage unit.
fn stores(world: &World, kind: Option<TileKind>) -> bool {
    kind.is_some_and(|k| world.resource::<Defs>().tile(k).storage.is_some())
}

/// The definition of the tile kind storage unit `unit` is on; `None` for
/// anything else.
pub fn unit_def(world: &World, unit: Entity) -> Option<&TileDef> {
    let StorageUnit(kind) = *world.get::<StorageUnit>(unit)?;
    Some(world.resource::<Defs>().tile(kind))
}

/// Tell every unit the kind of tile it is on, after loading a save.
pub fn note_kinds(world: &mut World, grids: &Grids) {
    let mut units = world.query::<(&Position, &mut StorageUnit)>();
    for (at, mut unit) in units.iter_mut(world) {
        let level = grids.get(at.grid).and_then(|g| g.level(at.z));
        if let Some(kind) = level.and_then(|l| l.tile_map.tile(at.x, at.y)) {
            unit.0 = kind;
        }
    }
}

/// The storage unit on tile `at`, if any.
pub fn unit_at(world: &World, at: Position) -> Option<Entity> {
    read::with::<StorageUnit>(world)
        .find(|(e, _)| e.get::<Position>() == Some(&at))
        .map(|(e, _)| e.id())
}

/// Give tile `at`, now of kind `kind`, the unit it should have: a new one
/// on a storage tile without one; on any other tile, none (what the old
/// unit held drops on the tile).
pub fn sync_tile(world: &mut World, at: Position, kind: Option<TileKind>) {
    let unit = unit_at(world, at);
    let stores = kind.filter(|&k| stores(world, Some(k)));
    match (stores, unit) {
        (Some(kind), None) => {
            spawn_with_id(world, (at, StorageUnit(kind)));
        }
        (Some(kind), Some(unit)) => {
            world.entity_mut(unit).insert(StorageUnit(kind));
        }
        (None, Some(unit)) => {
            let held = world
                .get::<Contents>(unit)
                .map_or(Vec::new(), |c| c.0.clone());
            for item in held {
                world.entity_mut(item).insert(at);
            }
            world.entity_mut(unit).despawn();
        }
        (None, None) => {}
    }
}

/// Give every storage tile of every grid and level a unit, row by row in a
/// fixed order (grid, level, y, x), so the `PersistId`s they get are the
/// same every run.
pub fn spawn_units(world: &mut World) {
    let defs = world.resource::<Defs>();
    let mut tiles: Vec<(Position, TileKind)> = Vec::new();
    for grid in world.resource::<Grids>().iter() {
        for (z, level) in grid.levels.iter() {
            let map = &level.tile_map;
            for y in 0..map.height() {
                for x in 0..map.width() {
                    match map.tile(x, y) {
                        Some(kind) if defs.tile(kind).storage.is_some() => {
                            tiles.push((Position::new(grid.id, x, y, z), kind));
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    for (at, kind) in tiles {
        sync_tile(world, at, Some(kind));
    }
}

#[cfg(test)]
mod tests;
