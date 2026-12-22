//! Refineries turn ore into what is built with, at the cost of a lot of
//! power and foul air.
//!
//! Someone loads a refinery ([`TileKind::Refinery`]) with one kind of ore
//! ([`load`]) and works at it ([`WorkingOn`] its tile) from its front. Each
//! tick it is on, has power and someone works at it ([`refining_system`],
//! between power and the air), the load gets further by their pace
//! ([`Work::Refine`]) and the tiles round it get carbon dioxide and heat.
//! Once all of it is done, what it made is put down in front, where crew
//! tidy it away from.
//!
//! Left alone it lets nothing out and keeps its ore and how far it is
//! ([`Refining`], saved), for whoever comes next. Without power, or
//! switched off, whoever worked at it is let go. Taken down or broken, it
//! leaves its ore on the floor. What it makes of what is in `refining.ron`.
//!
//! Crew do all this by themselves
//! ([`crate::game::jobs::JobKind::RefineOre`]).

use std::collections::BTreeMap;

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::activity::other;
use crate::game::atmosphere::{holds_air, Gas};
use crate::game::construction::ConstructionSite;
use crate::game::defs::{Defs, RecipeDef, Work};
use crate::game::equipment::{carried, stock};
use crate::game::front::Access;
use crate::game::grid::Grids;
use crate::game::heading::Heading;
use crate::game::level::Level;
use crate::game::orders::take_commands;
use crate::game::pawn_orders::beside;
use crate::game::schedule::with_grids;
use crate::game::systems::notify;
use crate::game::world::{
    Item, PersistId, PlayerCommand, Position, TileKind, TileState, WorkingOn,
};
use crate::game::{read, skills};

mod status;
#[cfg(test)]
mod tests;

pub use status::{status, Status};

/// The ore in a refinery, and how far it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Refining {
    /// The ore's item kind.
    pub ore: u16,
    pub count: u16,
    /// The work done on it, in percent of a plain tick, summed.
    pub done: u32,
}

/// What each loaded refinery of a level holds, by `(x, y)`.
pub type Loads = BTreeMap<(u16, u16), Refining>;

impl Refining {
    /// The work all of it takes, with `recipe`.
    pub fn work(&self, recipe: &RecipeDef) -> u32 {
        u32::from(self.count / recipe.input.1) * recipe.ticks * 100
    }
}

/// Whether the refinery at `(x, y)` of `level` is switched on and has
/// power; false where there is none.
pub fn runs(level: &Level, (x, y): (u16, u16)) -> bool {
    level.tile_map.tile(x, y) == Some(TileKind::Refinery)
        && level.tile_map.state(x, y) != Some(TileState::Machine { on: false })
        && level.power.powered.binary_search(&(x, y)).is_ok()
}

/// The level `at` is on.
fn level_of(grids: &Grids, at: Position) -> Option<&Level> {
    grids.get(at.grid)?.level(at.z)
}

/// Whether the refinery at `at` runs and has room for a load.
pub fn is_empty(grids: &Grids, at: Position) -> bool {
    level_of(grids, at).is_some_and(|l| runs(l, at.xy()) && !l.refining.contains_key(&at.xy()))
}

/// How many of the stack `item` the refinery at `at` takes: none while it
/// is loaded, does not run, or makes nothing of it.
pub fn takes(world: &World, grids: &Grids, at: Position, item: Entity) -> u16 {
    let free = is_empty(grids, at);
    let def = &world.resource::<Defs>().refining;
    let stack = world.get::<Item>(item).filter(|_| free);
    stack
        .and_then(|i| Some(def.takes(def.recipe(i.item_type_id)?, i.stack_count)))
        .unwrap_or(0)
}

/// Whether the refinery at `at` runs and has ore in it to work on.
pub fn is_ready(grids: &Grids, at: Position) -> bool {
    level_of(grids, at).is_some_and(|l| runs(l, at.xy()) && l.refining.contains_key(&at.xy()))
}

/// The refinery `who` faces from the side it is used from.
fn faced(world: &World, grids: &Grids, who: Entity) -> Option<Position> {
    let here = *world.get::<Position>(who)?;
    let (x, y) = here.faced(*world.get::<Heading>(who)?)?;
    let at = here.with_xy(x, y);
    let map = &level_of(grids, at)?.tile_map;
    let kind = map.tile(x, y).filter(|&k| k == TileKind::Refinery)?;
    let access = Access::of(world.resource::<Defs>(), kind, map.heading(x, y));
    access.reaches((x, y), here.xy()).then_some(at)
}

/// `who` sees to the refinery they face: loads it from the stack `item`
/// they carry, if it takes any, and works at it if it is loaded. Whether
/// there was anything to do.
pub fn tend(world: &mut World, grids: &mut Grids, who: Entity, item: Option<Entity>) -> bool {
    let Some(at) = faced(world, grids, who) else {
        return false;
    };
    if let Some(item) = item {
        load(world, grids, who, at, item);
    }
    let ready = is_ready(grids, at) && !has_site(world, at);
    if ready {
        world.entity_mut(who).insert(WorkingOn(at));
    }
    ready
}

/// `who` loads the refinery at `at` from the stack `item`, as much as goes
/// in.
fn load(world: &mut World, grids: &mut Grids, who: Entity, at: Position, item: Entity) {
    let count = takes(world, grids, at, item);
    let Some(ore) = world.get::<Item>(item).map(|i| i.item_type_id) else {
        return;
    };
    let mut loaded = 0;
    while loaded < count && stock::use_one(world, who, item).is_ok() {
        loaded += 1;
    }
    let level = grids.get_mut(at.grid).and_then(|g| g.level_mut(at.z));
    if let (Some(level), true) = (level, loaded > 0) {
        let count = loaded;
        level.refining.insert(
            at.xy(),
            Refining {
                ore,
                count,
                done: 0,
            },
        );
        other::loaded_ore(world, who, ore, count);
        notify(world, who, "Refining");
    }
}

/// Carries out [`PlayerCommand::Refine`]. Runs with the other uses of what
/// is ahead, before anyone's work.
pub fn tend_system(world: &mut World) {
    let orders = take_commands(world, |c| matches!(c, PlayerCommand::Refine { .. }));
    for order in orders {
        let PlayerCommand::Refine { item } = order.command else {
            continue;
        };
        let who = order.actor;
        let stack = item.and_then(|id| carried::find_by_id(world, who, id));
        with_grids(world, |world, grids| {
            tend(world, grids, who, stack.map(|c| c.item));
        });
    }
}

/// A tick of every loaded refinery, by grid, level and tile.
pub fn refining_system(world: &mut World) {
    with_grids(world, |world, grids| {
        let mut loaded: Vec<(Position, Refining)> = Vec::new();
        for grid in grids.iter() {
            for (z, level) in grid.levels.iter() {
                let loads = level.refining.iter();
                loaded.extend(loads.map(|(&(x, y), &r)| (Position::new(grid.id, x, y, z), r)));
            }
        }
        for (at, load) in loaded {
            refine(world, grids, at, load);
        }
    });
}

/// A tick of the refinery at `at`, which holds `load`.
fn refine(world: &mut World, grids: &mut Grids, at: Position, mut load: Refining) {
    let recipe = world.resource::<Defs>().refining.recipe(load.ore).copied();
    let Some(level) = grids.get_mut(at.grid).and_then(|g| g.level_mut(at.z)) else {
        return;
    };
    let there = level.tile_map.tile(at.x, at.y) == Some(TileKind::Refinery);
    let Some(recipe) = recipe.filter(|_| there) else {
        level.refining.remove(&at.xy());
        stock::pile_up(world, at, load.ore, load.count);
        return;
    };
    // Being mended or taken down, it stands still: they work on that.
    if has_site(world, at) {
        return;
    }
    let workers = workers(world, at);
    if !runs(level, at.xy()) {
        for who in workers {
            world.entity_mut(who).remove::<WorkingOn>();
        }
        return;
    }
    if workers.is_empty() {
        return;
    }
    foul(level, at, &recipe);
    for &who in &workers {
        load.done += skills::rate(world, who, Work::Refine);
        skills::practise(world, who, Work::Refine, skills::Amount::Tick);
    }
    if load.done < load.work(&recipe) {
        level.refining.insert(at.xy(), load);
        return;
    }
    level.refining.remove(&at.xy());
    let (x, y) = level
        .tile_map
        .heading(at.x, at.y)
        .step(at.x, at.y)
        .unwrap_or(at.xy());
    let made = load.count / recipe.input.1 * recipe.output.1;
    stock::pile_up(world, at.with_xy(x, y), recipe.output.0, made);
    other::refined(world, workers[0], recipe.output.0, made);
    for who in workers {
        skills::practise(world, who, Work::Refine, skills::Amount::Done);
        world.entity_mut(who).remove::<WorkingOn>();
    }
}

/// Whether there is a building site on it: whoever works there works on that.
pub fn has_site(world: &World, at: Position) -> bool {
    read::with::<ConstructionSite>(world).any(|(e, _)| e.get::<Position>() == Some(&at))
}

/// Who works at the refinery at `at`, facing it, by `PersistId`.
fn workers(world: &World, at: Position) -> Vec<Entity> {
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

/// What a tick of `recipe` does to the air: its gas and heat are shared by
/// the tiles beside the refinery at `at` that hold air.
fn foul(level: &mut Level, at: Position, recipe: &RecipeDef) {
    let tiles: Vec<(u16, u16)> = beside(at)
        .map(|(p, _)| p.xy())
        .filter(|&(x, y)| holds_air(&level.tile_map, x, y))
        .collect();
    let share = |all: u32| all / (tiles.len().max(1) as u32);
    for &(x, y) in &tiles {
        level
            .atmos
            .add_gas(x, y, Gas::CO2, share(recipe.co2_per_tick));
        level.atmos.add_heat(x, y, share(recipe.heat_per_tick));
    }
}
