//! Fuel: a decoration with a [`FuelDef`] (the reactor) burns it, the more
//! of its network's supply is drawn the faster ([`burn_permille`]), and
//! puts out nothing once it has none. It is loaded with its fuel item,
//! a whole item at a time, by whoever faces it with one
//! ([`PlayerCommand::Refuel`], or E with one in the active hand); crew are
//! sent to when it runs low ([`crate::game::jobs`]).
//!
//! A fuelled decoration with no [`ReactorFuel`] yet (a scene just made, a
//! test's reactor) is full: [`burn`] gives it one on its first tick.
//! Which item that is and what it is worth is data (`decorations.ron`), so
//! one kind of generator can burn something else than the next.

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use super::{network_at, NetworkPower};
use crate::game::defs::{Defs, FuelDef, Stat, StatOverrides};
use crate::game::equipment::{carried, stock};
use crate::game::grid::Grids;
use crate::game::objects::object_at;
use crate::game::orders::take_commands;
use crate::game::read;
use crate::game::schedule::TickCount;
use crate::game::skills;
use crate::game::systems::notify;
use crate::game::world::{Decoration, Heading, Item, PlayerCommand, Position};

/// The fuel left in a decoration that burns it. Saved.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReactorFuel(pub u32);

/// The fuel `kind` burns, if any.
pub fn fuel_def(defs: &Defs, kind: u16) -> Option<FuelDef> {
    defs.decoration(kind)?.fuel
}

/// The fuel left in `object` and what it burns; `None` for an object that
/// burns none.
pub fn fuel_of(world: &World, object: Entity) -> Option<(u32, FuelDef)> {
    let kind = world.get::<Decoration>(object)?.kind;
    let def = fuel_def(world.resource::<Defs>(), kind)?;
    let left = world
        .get::<ReactorFuel>(object)
        .map_or(def.capacity, |f| f.0);
    Some((left, def))
}

/// Whether `object` burns fuel and has none left: it puts out nothing.
pub fn is_out(world: &World, object: Entity) -> bool {
    fuel_of(world, object).is_some_and(|(left, _)| left == 0)
}

/// How fast fuel burns in an object at `at`, in thousandths of its
/// `burn_per_tick`: the share of its network's supply that is drawn, and no
/// less than its `idle_pct`.
pub fn burn_permille(grids: &Grids, at: Position, def: &FuelDef) -> u32 {
    let strain = network_at(grids, at).map_or(0, NetworkPower::strain_permille);
    u32::from(strain).max(u32::from(def.idle_pct) * 10)
}

/// How long `left` lasts in an object with `its` own stats that burns at
/// `permille` of its rate, in ticks; `None` when it burns none.
pub fn lasts(left: u32, def: &FuelDef, permille: u32, its: Option<&StatOverrides>) -> Option<u32> {
    let thrift = StatOverrides::mult(its, Stat::FuelBurnMult);
    let rate = u64::from(def.burn_per_tick) * u64::from(permille) * u64::from(thrift);
    let ticks = (u64::from(left) * 1_000_000).checked_div(rate)?;
    Some(u32::try_from(ticks).unwrap_or(u32::MAX))
}

/// What burns in the tick numbered `tick` (from 1) at `millionths` of
/// `per_tick`: whole units, spread so that they add up to the rate. It goes
/// by the tick count alone, so nothing is left over to save.
fn burnt(tick: u64, per_tick: u32, millionths: u32) -> u32 {
    let rate = u64::from(per_tick) * u64::from(millionths);
    let by = |tick: u64| tick.wrapping_mul(rate) / 1_000_000;
    u32::try_from(by(tick).saturating_sub(by(tick - 1))).unwrap_or(0)
}

/// A tick of burning, after power is shared out: every fuelled decoration
/// loses its burn, down to none; one without [`ReactorFuel`] gets it, full,
/// first.
pub fn burn(world: &mut World, grids: &Grids) {
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0) + 1;
    let defs = world.resource::<Defs>();
    let fuelled: Vec<(Entity, FuelDef, Option<u32>, u32)> = read::with::<Decoration>(world)
        .filter_map(|(e, d)| {
            let def = fuel_def(defs, d.kind)?;
            let at = *e.get::<Position>()?;
            let thrift = StatOverrides::mult(e.get(), Stat::FuelBurnMult);
            let millionths = burn_permille(grids, at, &def).saturating_mul(thrift);
            let gone = burnt(tick, def.burn_per_tick, millionths);
            Some((e.id(), def, e.get::<ReactorFuel>().map(|f| f.0), gone))
        })
        .collect();
    for (object, def, left, gone) in fuelled {
        let left = left.unwrap_or(def.capacity).saturating_sub(gone);
        // Written in place: putting a component on anew costs far more.
        match world.get_mut::<ReactorFuel>(object) {
            Some(mut fuel) => fuel.0 = left,
            None => {
                world.entity_mut(object).insert(ReactorFuel(left));
            }
        }
    }
}

/// How many of `item`'s stack `object` takes: whole items of its fuel that
/// fit.
pub fn takes(world: &World, object: Entity, item: Entity) -> u16 {
    let (Some((left, def)), Some(stack)) = (fuel_of(world, object), world.get::<Item>(item)) else {
        return 0;
    };
    if stack.item_type_id != def.item {
        return 0;
    }
    let room = (def.capacity - left.min(def.capacity)) / def.per_item;
    u16::try_from(room)
        .unwrap_or(u16::MAX)
        .min(stack.stack_count)
}

/// `who` loads `object` from the stack `item` they carry: as many whole
/// items as fit. Returns how many.
pub fn load(world: &mut World, who: Entity, object: Entity, item: Entity) -> u16 {
    let n = takes(world, object, item);
    let Some((left, def)) = fuel_of(world, object) else {
        return 0;
    };
    let mut loaded = 0;
    while loaded < n && stock::use_one(world, who, item).is_ok() {
        loaded += 1;
    }
    let fuel = left + def.per_item * u32::from(loaded);
    world.entity_mut(object).insert(ReactorFuel(fuel));
    loaded
}

/// The fuelled object on the tile `who` faces, if any.
pub fn faced_fuelled(world: &World, who: Entity) -> Option<Entity> {
    let at = *world.get::<Position>(who)?;
    let heading = *world.get::<Heading>(who)?;
    let (x, y) = at.faced(heading)?;
    let object = object_at(world, at.with_xy(x, y))?.entity;
    fuel_of(world, object).map(|_| object)
}

/// Refuel system: carries out [`PlayerCommand::Refuel`]: the actor loads
/// the object they face from the stack they name.
pub fn refuel_system(world: &mut World) {
    let orders = take_commands(world, |c| matches!(c, PlayerCommand::Refuel { .. }));
    for order in orders {
        let PlayerCommand::Refuel { item } = order.command else {
            continue;
        };
        let who = order.actor;
        let stack = carried::find_by_id(world, who, item).map(|c| c.item);
        let (Some(stack), Some(object)) = (stack, faced_fuelled(world, who)) else {
            continue;
        };
        refuel(world, who, object, stack);
    }
}

/// `who` loads `object` from `stack`, and is told how it went.
pub fn refuel(world: &mut World, who: Entity, object: Entity, stack: Entity) {
    let item = world.get::<Item>(stack).map_or(0, |i| i.item_type_id);
    let loaded = load(world, who, object, stack);
    let text = match loaded {
        0 => "It takes no more of that",
        _ => "Refuelled",
    };
    if loaded > 0 {
        let defs = world.resource::<Defs>();
        let kind = world.get::<Decoration>(object).map(|d| d.kind);
        let def = kind.and_then(|k| defs.decoration(k));
        let object = def.map_or("reactor".to_string(), |d| d.name.clone());
        let item = defs.item_name(item).to_string();
        crate::game::activity::other::refuelled(world, who, &object, loaded, &item);
        skills::practise(world, who, skills::Work::Refuel, skills::Amount::Done);
    }
    notify(world, who, text);
}

#[cfg(test)]
mod tests;
