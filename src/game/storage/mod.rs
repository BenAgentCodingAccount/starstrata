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
use crate::game::world::{Heading, Position, TileKind, TileMap};

pub mod stockpile;

/// Whether a tile of `kind` has a storage unit.
fn stores(world: &World, kind: Option<TileKind>) -> bool {
    kind.is_some_and(|k| world.resource::<Defs>().tile(k).storage.is_some())
}

/// The definition of the tile kind storage unit `unit` is on; `None` for
/// anything else.
pub fn unit_def(world: &World, unit: Entity) -> Option<&TileDef> {
    let kind = world.get::<StorageUnit>(unit)?.kind;
    Some(world.resource::<Defs>().tile(kind))
}

/// Tell every unit the kind of tile it is on and its front, after loading a
/// save or turning them.
pub fn note_kinds(world: &mut World, grids: &Grids) {
    let defs = world.resource::<Defs>().clone();
    let mut units = world.query::<(&Position, &mut StorageUnit)>();
    for (at, mut unit) in units.iter_mut(world) {
        let level = grids.get(at.grid).and_then(|g| g.level(at.z));
        if let Some(stands) = level.and_then(|l| Stands::on(&l.tile_map, at)) {
            *unit = stands.unit(&defs);
        }
    }
}

/// Whether anyone can stand where storage unit `unit` is used from.
pub fn can_be_used(world: &World, grids: &Grids, unit: Entity) -> bool {
    let (Some(it), Some(at)) = (world.get::<StorageUnit>(unit), world.get::<Position>(unit)) else {
        return false;
    };
    let level = grids.get(at.grid).and_then(|g| g.level(at.z));
    let defs = world.resource::<Defs>();
    level.is_some_and(|l| crate::game::front::can_be_used(defs, l, at.xy(), it.front))
}

/// The storage unit on tile `at`, if any.
pub fn unit_at(world: &World, at: Position) -> Option<Entity> {
    read::with::<StorageUnit>(world)
        .find(|(e, _)| e.get::<Position>() == Some(&at))
        .map(|(e, _)| e.id())
}

/// What stands on a tile, and the way it faces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stands(pub TileKind, pub Heading);

impl Stands {
    /// What is on tile `at` of its level's `map`.
    pub fn on(map: &TileMap, at: &Position) -> Option<Self> {
        Some(Self(map.tile(at.x, at.y)?, map.heading(at.x, at.y)))
    }

    /// The unit it has, if it has one.
    fn unit(self, defs: &Defs) -> StorageUnit {
        StorageUnit {
            kind: self.0,
            front: crate::game::front::of(defs, self.0, self.1),
        }
    }
}

/// Give tile `at`, with `now` on it, the unit it should have: a new one
/// on a storage tile without one; on any other tile, none (what the old
/// unit held drops on the tile).
pub fn sync_tile(world: &mut World, at: Position, now: Option<Stands>) {
    let unit = unit_at(world, at);
    let stores = now.filter(|now| stores(world, Some(now.0)));
    match (stores, unit) {
        (Some(now), None) => {
            spawn_with_id(world, (at, now.unit(world.resource::<Defs>())));
        }
        (Some(now), Some(unit)) => {
            let now = now.unit(world.resource::<Defs>());
            world.entity_mut(unit).insert(now);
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
    let mut tiles: Vec<(Position, Stands)> = Vec::new();
    for grid in world.resource::<Grids>().iter() {
        for (z, level) in grid.levels.iter() {
            let map = &level.tile_map;
            for y in 0..map.height() {
                for x in 0..map.width() {
                    match map.tile(x, y) {
                        Some(kind) if defs.tile(kind).storage.is_some() => {
                            let stands = Stands(kind, map.heading(x, y));
                            tiles.push((Position::new(grid.id, x, y, z), stands));
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    for (at, stands) in tiles {
        sync_tile(world, at, Some(stands));
    }
}

#[cfg(test)]
mod tests;
