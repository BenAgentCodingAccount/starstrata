//! Putting fires out: a fire extinguisher sprays a few tiles off, and what
//! burns there and beside it goes out and cools (`fire.ron`
//! `extinguisher`). The player sprays with [`PlayerCommand::Spray`], crew
//! as a job ([`crate::game::jobs`]).

use bevy_ecs::entity::Entity;
use bevy_ecs::system::Resource;
use bevy_ecs::world::World;

use super::{tiles, Burning};
use crate::game::activity::other::put_out;
use crate::game::defs::Defs;
use crate::game::equipment::carried;
use crate::game::grid::Grids;
use crate::game::orders::take_commands;
use crate::game::read::with;
use crate::game::schedule::{with_grids, TickCount};
use crate::game::sight::in_sight;
use crate::game::workplace::level_of;
use crate::game::world::{Heading, Item, PersistId, PlayerCommand, Position};

/// How many ticks viewports are told of a spray.
const SHOWN_TICKS: u64 = 6;

/// A spray from an extinguisher.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spray {
    pub from: Position,
    pub to: Position,
    /// When.
    pub tick: u64,
}

/// The sprays of the last few ticks, for viewports to draw. Never saved,
/// hashed or read by the simulation.
#[derive(Resource, Debug, Default)]
pub struct Sprays(pub Vec<Spray>);

/// Whether `item` is a fire extinguisher.
pub fn is_extinguisher(world: &World, item: Entity) -> bool {
    let kind = world.get::<Item>(item).map(|i| i.item_type_id);
    kind == Some(world.resource::<Defs>().fire.extinguisher.item)
}

/// The fire extinguisher `who` carries, if any.
pub fn extinguisher_of(world: &World, who: Entity) -> Option<Entity> {
    let mut all = carried::carried(world, who).into_iter().map(|c| c.item);
    all.find(|&item| is_extinguisher(world, item))
}

/// Whether what is sprayed at `from` gets to `to`: near enough, on the
/// level, with nothing in between.
pub fn reaches(world: &World, grids: &Grids, from: Position, to: Position) -> bool {
    let defs = world.resource::<Defs>();
    let reach = u16::from(defs.fire.extinguisher.reach);
    (from.grid, from.z) == (to.grid, to.z)
        && from.x.abs_diff(to.x).max(from.y.abs_diff(to.y)) <= reach
        && level_of(grids, from).is_some_and(|l| in_sight(defs, l, from.xy(), to.xy()))
}

/// Carries out [`PlayerCommand::Spray`], just before the fires burn.
pub fn spray_system(world: &mut World) {
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    if let Some(mut sprays) = world.get_resource_mut::<Sprays>() {
        sprays.0.retain(|s| s.tick + SHOWN_TICKS > tick);
    }
    for order in take_commands(world, |c| matches!(c, PlayerCommand::Spray { .. })) {
        let PlayerCommand::Spray { dx, dy } = order.command else {
            continue;
        };
        let at = world.get::<Position>(order.actor).copied();
        let to = at.and_then(|at| {
            let x = at.x.checked_add_signed(i16::from(dx))?;
            let y = at.y.checked_add_signed(i16::from(dy))?;
            Some(at.with_xy(x, y))
        });
        if let Some(to) = to {
            with_grids(world, |world, grids| {
                spray(world, grids, order.actor, to);
            });
        }
    }
}

/// `who` turns to `to` and sprays it, with an extinguisher they carry.
/// Returns whether they could.
pub fn spray(world: &mut World, grids: &mut Grids, who: Entity, to: Position) -> bool {
    let Some(&from) = world.get::<Position>(who) else {
        return false;
    };
    if extinguisher_of(world, who).is_none() || !reaches(world, grids, from, to) {
        return false;
    }
    let (dx, dy) = (
        i32::from(to.x) - i32::from(from.x),
        i32::from(to.y) - i32::from(from.y),
    );
    // The way it is more.
    let way = match dx.abs() > dy.abs() {
        true => Heading::from_offset(dx.signum() as i8, 0),
        false => Heading::from_offset(0, dy.signum() as i8),
    };
    if let Some(way) = way {
        world.entity_mut(who).insert(way);
    }
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    world
        .get_resource_or_insert_with(Sprays::default)
        .0
        .push(Spray { from, to, tick });
    douse(world, grids, from, to, who);
    true
}

/// What burns at `to` and on the tiles round it that the spray gets to from
/// `from` goes out, and the air there cools.
fn douse(world: &mut World, grids: &mut Grids, from: Position, to: Position, who: Entity) {
    let cool_pct = world.resource::<Defs>().fire.extinguisher.cool_pct;
    let mut wet = vec![to];
    wet.extend(crate::game::pawn_orders::beside(to).map(|(side, _)| side));
    wet.retain(|&at| {
        at == to || (reaches(world, grids, from, at) && reaches(world, grids, to, at))
    });
    let mut out = false;
    for &at in &wet {
        if let Some(level) = grids.get_mut(at.grid).and_then(|g| g.level_mut(at.z)) {
            level.atmos.chill(at.x, at.y, cool_pct);
        }
        if let Some(fire) = tiles::fire_at(world, at) {
            world.despawn(fire);
            out = true;
        }
        for item in burning_at(world, at) {
            world.entity_mut(item).remove::<Burning>();
            out = true;
        }
    }
    if out {
        put_out(world, who, to);
    }
}

/// The items on fire on the tile `at`, by `PersistId`.
fn burning_at(world: &World, at: Position) -> Vec<Entity> {
    let mut here: Vec<(u64, Entity)> = with::<Burning>(world)
        .filter(|(e, _)| e.get::<Position>() == Some(&at))
        .filter_map(|(e, _)| Some((e.get::<PersistId>()?.0, e.id())))
        .collect();
    here.sort_unstable_by_key(|&(id, _)| id);
    here.into_iter().map(|(_, item)| item).collect()
}

/// Every tile on the player's grids that something burns on, in order.
pub fn on_players_grids(world: &World, grids: &Grids) -> Vec<Position> {
    let items = with::<Burning>(world).filter_map(|(e, _)| e.get::<Position>().copied());
    let own = with::<super::TileFire>(world).filter_map(|(e, _)| e.get::<Position>().copied());
    let mut all: Vec<Position> = items
        .chain(own)
        .filter(|at| grids.get(at.grid).is_some_and(|g| g.owner.is_player()))
        .collect();
    all.sort_unstable_by_key(|p| (p.grid, p.z, p.y, p.x));
    all.dedup();
    all
}
