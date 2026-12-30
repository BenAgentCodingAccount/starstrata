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
use bevy_ecs::system::Resource;
use bevy_ecs::world::World;

use crate::game::crafting::Ware;
use crate::game::defs::{Defs, TileDef};
use crate::game::equipment::carried::used_ml;
use crate::game::equipment::stock::pile_up_made;
use crate::game::equipment::{Contents, StorageUnit};
use crate::game::fast_hash::FastMap;
use crate::game::grid::{Grid, Grids};
use crate::game::read;
use crate::game::reservations::ReservedFor;
use crate::game::spawn_with_id;
use crate::game::world::{Heading, Item, Position, TileKind, TileMap};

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

/// Tell every unit the kind of tile it is on and its sides, after loading a
/// save or turning them.
pub fn note_kinds(world: &mut World, grids: &Grids) {
    let defs = world.resource::<Defs>().clone();
    let mut units = world.query::<(Entity, &Position, &mut StorageUnit)>();
    let mut noted = UnitsAt::default();
    for (entity, at, mut unit) in units.iter_mut(world) {
        noted.0.insert(*at, entity);
        let level = grids.get(at.grid).and_then(|g| g.level(at.z));
        if let Some(stands) = level.and_then(|l| Stands::on(&l.tile_map, at)) {
            *unit = stands.unit(&defs);
        }
    }
    world.insert_resource(noted);
}

/// Whether anyone can stand where storage unit `unit` is used from.
pub fn can_be_used(world: &World, grids: &Grids, unit: Entity) -> bool {
    let (Some(it), Some(at)) = (world.get::<StorageUnit>(unit), world.get::<Position>(unit)) else {
        return false;
    };
    let level = grids.get(at.grid).and_then(|g| g.level(at.z));
    let defs = world.resource::<Defs>();
    level.is_some_and(|l| !it.access.stands(defs, l, at.xy()).is_empty())
}

/// Every storage unit by its tile, so that [`unit_at`] need not look through
/// them all. A unit never moves; [`sync_tile`] notes those it makes and
/// [`note_kinds`] those of a loaded game. Not saved.
#[derive(Resource, Debug, Default)]
struct UnitsAt(FastMap<Position, Entity>);

/// The storage unit on tile `at`, if any.
pub fn unit_at(world: &World, at: Position) -> Option<Entity> {
    let Some(units) = world.get_resource::<UnitsAt>() else {
        return look_for_unit(world, at);
    };
    // One may have gone with its whole grid.
    let still = |&e: &Entity| {
        world.get::<StorageUnit>(e).is_some() && world.get::<Position>(e) == Some(&at)
    };
    let unit = units.0.get(&at).copied().filter(still);
    #[cfg(test)]
    assert_eq!(unit, look_for_unit(world, at), "a unit nobody noted");
    unit
}

/// [`unit_at`], found by looking through every unit.
fn look_for_unit(world: &World, at: Position) -> Option<Entity> {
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
            access: crate::game::front::Access::of(defs, self.0, self.1),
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
            let unit = spawn_with_id(world, (at, now.unit(world.resource::<Defs>())));
            let mut units = world.get_resource_or_insert_with(UnitsAt::default);
            units.0.insert(at, unit);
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
            if let Some(mut units) = world.get_resource_mut::<UnitsAt>() {
                units.0.remove(&at);
            }
        }
        (None, None) => {}
    }
}

/// Give every storage tile of every grid and level a unit, row by row in a
/// fixed order (grid, level, y, x), so the `PersistId`s they get are the
/// same every run.
pub fn spawn_units(world: &mut World) {
    let defs = world.resource::<Defs>();
    let grids = world.resource::<Grids>().iter();
    let tiles: Vec<_> = grids.flat_map(|g| storing_tiles(defs, g)).collect();
    for (at, stands) in tiles {
        sync_tile(world, at, Some(stands));
    }
}

/// [`spawn_units`] for one grid, new in the world.
pub fn spawn_units_on(world: &mut World, grid: &Grid) {
    for (at, stands) in storing_tiles(world.resource::<Defs>(), grid) {
        sync_tile(world, at, Some(stands));
    }
}

/// Every tile of `grid` that stores things, by level, row and column.
fn storing_tiles(defs: &Defs, grid: &Grid) -> Vec<(Position, Stands)> {
    let mut tiles = Vec::new();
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
    tiles
}

/// Put `count` of item `kind` (a kit filled) in the unit at `at`, or on
/// its floor when it has none. For stocking a new place.
pub fn put_in(world: &mut World, at: Position, kind: u16, count: u16) {
    let item = world.resource::<Defs>().new_item(kind, count);
    let Some(unit) = unit_at(world, at) else {
        spawn_with_id(world, (at, item));
        return;
    };
    let stack = spawn_with_id(world, item);
    crate::game::equipment::kit::fill_kit(world, stack);
    let held = world.get::<Contents>(unit);
    let mut held = held.map_or(Vec::new(), |c| c.0.clone());
    held.push(stack);
    world.entity_mut(unit).insert(Contents(held));
}

/// Put `count` new `ware` into the unit on `at` as far as it takes them,
/// topping up what it holds first, and the rest on the floor.
pub fn stow(world: &mut World, at: Position, ware: Ware, count: u16) {
    let went_in = unit_at(world, at).map_or(0, |unit| stow_in(world, unit, ware, count));
    pile_up_made(world, at, (ware.item, ware.variant), count - went_in);
}

/// How many of item `kind` still go into `unit`.
fn room_for(world: &World, unit: Entity, kind: u16) -> u16 {
    let kind = world.resource::<Defs>().item(kind);
    let holds = unit_def(world, unit).and_then(|def| def.storage.as_ref());
    let Some((kind, holds)) = kind.zip(holds).filter(|(k, h)| h.admits(k)) else {
        return 0;
    };
    let room = u64::from(holds.capacity_ml).saturating_sub(used_ml(world, unit));
    u16::try_from(room / u64::from(kind.volume_ml.max(1))).unwrap_or(u16::MAX)
}

/// Put what `unit` takes of `count` new `ware` into it: how many.
fn stow_in(world: &mut World, unit: Entity, ware: Ware, count: u16) -> u16 {
    let takes = room_for(world, unit, ware.item).min(count);
    let mut left = takes;
    let mut held = world
        .get::<Contents>(unit)
        .map_or(Vec::new(), |c| c.0.clone());
    for &stack in &held {
        let claimed = world.get::<ReservedFor>(stack).is_some();
        if claimed
            || !world
                .get::<Item>(stack)
                .is_some_and(|i| Ware::of(i) == ware)
        {
            continue;
        }
        if let Some(mut item) = world.get_mut::<Item>(stack) {
            let more = left.min(item.space_remaining());
            item.stack_count += more;
            left -= more;
        }
    }
    while left > 0 {
        let mut item = world.resource::<Defs>().new_item(ware.item, left);
        item.variant = ware.variant;
        item.stack_count = left.min(item.max_stack);
        left -= item.stack_count;
        held.push(spawn_with_id(world, item));
    }
    world.entity_mut(unit).insert(Contents(held));
    takes
}

#[cfg(test)]
mod tests;
