//! Where on its tile a loose item lies: put down at a chosen spot
//! ([`PlayerCommand::Place`]), or, for everything else, on the first free
//! one, so things on one tile lie side by side ([`spot_system`]).

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::{With, Without};
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::defs::Defs;
use crate::game::equipment::{carried, rules};
use crate::game::grid::Grids;
use crate::game::heading::Heading;
use crate::game::orders::take_commands;
use crate::game::pathfinding::crew_can_stand;
use crate::game::read;
use crate::game::world::{Item, PersistId, PlayerCommand, Position, TileKind};

/// The farthest from the middle of its tile an item lies, either way, in
/// [`Spot`]'s units.
pub const FARTHEST: i8 = 20;

/// Units of a [`Spot`] to a tile.
pub const PER_TILE: i8 = 64;

/// How far apart two items' middles are, at least along one axis, not to lie
/// on one spot.
const APART: u8 = 9;

/// Where things nobody chose a spot for go, in turn.
const FREE: [Spot; 9] = [
    Spot { x: 0, y: 0 },
    Spot { x: -17, y: -15 },
    Spot { x: 17, y: 15 },
    Spot { x: 17, y: -15 },
    Spot { x: -17, y: 15 },
    Spot { x: 0, y: -19 },
    Spot { x: 0, y: 19 },
    Spot { x: -20, y: 0 },
    Spot { x: 20, y: 0 },
];

/// Where a loose item lies: the way from the middle of its tile to its own,
/// right and down along its grid, in 1/64 tiles ([`PER_TILE`]). Taken off
/// with its `Position` when someone picks it up. Saved.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Spot {
    pub x: i8,
    pub y: i8,
}

impl Spot {
    /// The spot at `(x, y)` of a tile, each from 0 to 1, no farther out than
    /// [`FARTHEST`].
    pub fn at(x: f32, y: f32) -> Self {
        let from_middle = |v: f32| ((v - 0.5) * f32::from(PER_TILE)).round() as i8;
        let (x, y) = (from_middle(x), from_middle(y));
        Self { x, y }.on_tile()
    }

    /// The way from the middle of its tile, in tiles.
    pub fn in_tiles(self) -> (f32, f32) {
        let tiles = |v: i8| f32::from(v) / f32::from(PER_TILE);
        (tiles(self.x), tiles(self.y))
    }

    fn on_tile(self) -> Self {
        Self {
            x: self.x.clamp(-FARTHEST, FARTHEST),
            y: self.y.clamp(-FARTHEST, FARTHEST),
        }
    }

    fn is_on(self, other: Self) -> bool {
        self.x.abs_diff(other.x) < APART && self.y.abs_diff(other.y) < APART
    }
}

/// Whether things can be put down on `at`: someone could stand there, and it
/// is no doorway and no machine.
pub fn takes_things(defs: &Defs, grids: &Grids, at: Position) -> bool {
    let level = grids.get(at.grid);
    let Some(level) = level.and_then(|g| g.level(at.z)) else {
        return false;
    };
    crew_can_stand(defs, level, at.x, at.y)
        && level.tile_map.tile(at.x, at.y).is_some_and(|kind| {
            !kind.is_machine() && !matches!(kind, TileKind::Door | TileKind::Airlock)
        })
}

/// The first spot of [`FREE`] that none of `there` is on; with none free,
/// one after the other.
fn first_free<I: Iterator<Item = Spot>>(there: impl Fn() -> I) -> Spot {
    let free = FREE.into_iter().find(|f| !there().any(|s| s.is_on(*f)));
    free.unwrap_or_else(|| FREE[there().count() % FREE.len()])
}

/// Where the next thing put down on `at` would lie by itself.
pub fn free_spot(world: &World, at: Position) -> Spot {
    let lying: Vec<Spot> = read::with::<Spot>(world)
        .filter(|(e, _)| e.get::<Position>() == Some(&at))
        .map(|(_, spot)| *spot)
        .collect();
    first_free(|| lying.iter().copied())
}

/// Carry out this tick's `Place` commands, then give each loose item without
/// a [`Spot`] the first free one of its tile, by `PersistId`; with none free,
/// one after the other.
pub fn spot_system(world: &mut World) {
    for order in take_commands(world, |c| matches!(c, PlayerCommand::Place { .. })) {
        if let PlayerCommand::Place {
            item,
            count,
            dx,
            dy,
            spot,
        } = order.command
        {
            place(world, order.actor, (item, count), (dx, dy), spot);
        }
    }
    let mut loose =
        world.query_filtered::<(Entity, &PersistId, &Position), (With<Item>, Without<Spot>)>();
    let mut loose: Vec<_> = loose
        .iter(world)
        .map(|(e, id, at)| (id.0, e, *at))
        .collect();
    if loose.is_empty() {
        return;
    }
    loose.sort_unstable_by_key(|l| l.0);
    let mut lying = world.query_filtered::<(&Position, &Spot), With<Item>>();
    let near = |at: &Position| loose.iter().any(|l| l.2 == *at);
    let mut lying: Vec<(Position, Spot)> = lying
        .iter(world)
        .filter(|(at, _)| near(at))
        .map(|(at, spot)| (*at, *spot))
        .collect();
    for (_, item, at) in loose {
        let there = || lying.iter().filter(|l| l.0 == at).map(|l| l.1);
        let spot = first_free(there);
        world.entity_mut(item).insert(spot);
        lying.push((at, spot));
    }
}

/// `who` puts `count` of the stack `item` they carry down at `spot` of the tile
/// `way` from them, when it is in reach and takes things.
fn place(
    world: &mut World,
    who: Entity,
    (item, count): (u64, u16),
    way: (i8, i8),
    spot: Spot,
) -> Option<()> {
    let here = *world.get::<Position>(who)?;
    let facing = world.get::<Heading>(who).copied().unwrap_or_default();
    let x = here.x.checked_add_signed(way.0.into())?;
    let y = here.y.checked_add_signed(way.1.into())?;
    let at = here.with_xy(x, y);
    if !facing.reaches(way.0, way.1) || !takes_things(world.resource(), world.resource(), at) {
        return None;
    }
    let item = carried::find_by_id(world, who, item)?.item;
    let item = rules::put_down(world, who, item, count, at).ok()?;
    world.entity_mut(item).insert(spot.on_tile());
    Some(())
}

#[cfg(test)]
mod tests;
