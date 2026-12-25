//! Machines someone works at from their front (refineries, fabricators, sensor consoles, trays):
//! which one someone faces, who works at one, where what it makes is put
//! down. What the work does is each machine's own.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::construction::ConstructionSite;
use crate::game::defs::Defs;
use crate::game::front::Access;
use crate::game::grid::Grids;
use crate::game::heading::Heading;
use crate::game::level::Level;
use crate::game::read;
use crate::game::world::{PersistId, Position, TileKind, WorkingOn};

/// Whether a tile of `kind` is worked at with no building site on it.
pub fn is_worked_at(kind: TileKind) -> bool {
    matches!(
        kind,
        TileKind::Refinery
            | TileKind::Fabricator
            | TileKind::Stove
            | TileKind::SensorConsole
            | TileKind::Hydroponics
    )
}

/// The level `at` is on.
pub fn level_of(grids: &Grids, at: Position) -> Option<&Level> {
    grids.get(at.grid)?.level(at.z)
}

/// The machine of `kind` that `who` faces from the side it is used from.
pub fn faced(world: &World, grids: &Grids, who: Entity, kind: TileKind) -> Option<Position> {
    let here = *world.get::<Position>(who)?;
    let (x, y) = here.faced(*world.get::<Heading>(who)?)?;
    let at = here.with_xy(x, y);
    let map = &level_of(grids, at)?.tile_map;
    map.tile(x, y).filter(|&k| k == kind)?;
    let access = Access::of(world.resource::<Defs>(), kind, map.heading(x, y));
    access.reaches((x, y), here.xy()).then_some(at)
}

/// The tile in front of the machine at `at`, or its own at the map's edge:
/// where what it makes is put down.
pub fn front(level: &Level, at: Position) -> Position {
    let ahead = level.tile_map.heading(at.x, at.y).step(at.x, at.y);
    let (x, y) = ahead.unwrap_or(at.xy());
    at.with_xy(x, y)
}

/// Whether there is a building site on it: whoever works there works on that.
pub fn has_site(world: &World, at: Position) -> bool {
    read::with::<ConstructionSite>(world).any(|(e, _)| e.get::<Position>() == Some(&at))
}

/// Who works at the machine at `at`, facing it, by `PersistId`.
pub fn workers(world: &World, at: Position) -> Vec<Entity> {
    let faces = |here: &Position, way: &Heading| {
        here.faced(*way).map(|(x, y)| here.with_xy(x, y)) == Some(at)
    };
    let mut found: Vec<(u64, Entity)> = read::with::<WorkingOn>(world)
        .filter(|(e, on)| {
            on.0 == at
                && e.get::<Position>()
                    .zip(e.get::<Heading>())
                    .is_some_and(|(here, way)| faces(here, way))
        })
        .filter_map(|(e, _)| Some((e.get::<PersistId>()?.0, e.id())))
        .collect();
    found.sort_unstable();
    found.into_iter().map(|(_, who)| who).collect()
}

/// Everyone who works at the machine at `at` stops.
pub fn let_go(world: &mut World, at: Position) {
    for who in workers(world, at) {
        world.entity_mut(who).remove::<WorkingOn>();
    }
}
