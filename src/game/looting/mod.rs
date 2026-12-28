//! Taking things off the fallen: from the dead of any side, and from an
//! enemy who is down ([`is_open_to`]). Never by itself: someone is told to,
//! or the player does it.
//!
//! What is in a hand, a pocket or a bag comes away at once; what is worn
//! takes its slot's time (`slots.ron` `strip_ticks`), which either of them
//! moving, or the one lying there getting up, breaks off. What the taker has
//! no room for lies on the floor by the fallen.
//!
//! [`loot_system`] runs right after the item system. An item changes hands
//! through the equipment rules: put down off the one, picked up by the
//! other.

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::activity::other::looted;
use crate::game::allegiance::allegiance_of;
use crate::game::defs::Defs;
use crate::game::equipment::outside::in_reach;
use crate::game::equipment::{carried, rules, EquipSlot, Equipment, Location};
use crate::game::grid::GridOwner;
use crate::game::medical::{is_downed, Body};
use crate::game::orders::take_commands;
use crate::game::persist_index::by_id;
use crate::game::read;
use crate::game::world::{PersistId, PlayerCommand, Position};

/// Someone taking things off the fallen. Saved.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Looting {
    /// Whom from, by `PersistId`.
    pub from: u64,
    /// The items still to take, by `PersistId`, in order.
    pub wanted: Vec<u64>,
    /// Everything else too, after those.
    pub all: bool,
    /// Ticks still to go on what is being taken off now.
    pub left: u16,
    /// Ticks that takes altogether.
    pub total: u16,
    /// Where the taker stood when it began.
    pub at: Position,
    /// Where the fallen lay when it began.
    pub from_at: Position,
}

/// Whether those of `side` may take what `from` has: they are dead, or an
/// enemy and down.
pub fn is_open_to(world: &World, side: GridOwner, from: Entity) -> bool {
    let Some(body) = world.get::<Body>(from) else {
        return false;
    };
    body.dead || (is_downed(world, from) && side.is_hostile_to(allegiance_of(world, from)))
}

/// Whether `who` may take what `from` has, however far away.
pub fn may_loot(world: &World, who: Entity, from: Entity) -> bool {
    who != from && is_open_to(world, allegiance_of(world, who), from)
}

/// Whether there is something to take off `from`: `item`, or anything.
pub fn has(world: &World, from: Entity, item: Option<u64>) -> bool {
    match item {
        Some(id) => carried::find_by_id(world, from, id).is_some(),
        None => next_of_all(world, from).is_some(),
    }
}

/// What `who` is taking off someone now.
pub fn taking(world: &World, who: Entity) -> Option<Entity> {
    let looting = world.get::<Looting>(who)?;
    next(world, by_id(world, looting.from)?, looting)
}

/// The ticks taking `item` off `from` takes: its slot's, none out of a bag.
fn ticks(world: &World, from: Entity, item: Entity) -> u16 {
    match carried::find(world, from, item).map(|c| c.at) {
        Some(Location::Worn(slot)) => world.resource::<Defs>().slot(slot).strip_ticks,
        _ => 0,
    }
}

/// The next to take when taking everything: what comes away soonest first,
/// and nothing before what hangs on it (`slots.ron` `requires`).
fn next_of_all(world: &World, from: Entity) -> Option<Entity> {
    let defs = world.resource::<Defs>();
    let filled: Vec<_> = world.get::<Equipment>(from)?.filled().collect();
    let holds = |slot| {
        let mut others = filled.iter();
        others.any(|&(other, _)| defs.slot(other).requires == Some(slot))
    };
    let free = filled.iter().filter(|&&(slot, _)| !holds(slot));
    free.min_by_key(|&&(slot, _)| defs.slot(slot).strip_ticks)
        .map(|&(_, item)| item)
}

/// All `from` has on but what is in the slots `kept` comes off, onto the
/// floor where they lie.
pub(crate) fn undress(world: &mut World, from: Entity, kept: &[EquipSlot]) {
    let Some(&at) = world.get::<Position>(from) else {
        return;
    };
    let worn = world.get::<Equipment>(from);
    let worn = worn.into_iter().flat_map(|e| e.filled());
    let off: Vec<Entity> = worn
        .filter(|(slot, _)| !kept.contains(slot))
        .map(|(_, item)| item)
        .collect();
    for item in off {
        // What hung on something else is down already.
        let _ = rules::put_down(world, from, item, u16::MAX, at);
    }
}

/// The next `looting` takes off `from`.
fn next(world: &World, from: Entity, looting: &Looting) -> Option<Entity> {
    let mut wanted = looting.wanted.iter();
    wanted
        .find_map(|&id| carried::find_by_id(world, from, id))
        .map(|c| c.item)
        .or_else(|| looting.all.then(|| next_of_all(world, from)).flatten())
}

/// Loot system: each actor's `Loot` command, then a tick of everyone's
/// [`Looting`], by `PersistId`.
pub fn loot_system(world: &mut World) {
    for order in take_commands(world, |c| matches!(c, PlayerCommand::Loot { .. })) {
        if let PlayerCommand::Loot { from, item } = order.command {
            start(world, order.actor, from, item);
        }
    }
    let mut under_way: Vec<(u64, Entity)> = read::with::<Looting>(world)
        .filter_map(|(e, _)| Some((e.get::<PersistId>()?.0, e.id())))
        .collect();
    under_way.sort_unstable();
    for (_, who) in under_way {
        progress(world, who);
    }
}

/// `who` begins taking `item` (everything when `None`) off `from`, or adds
/// it to what they are taking off them already.
fn start(world: &mut World, who: Entity, from: u64, item: Option<u64>) {
    if let Some(mut looting) = world.get_mut::<Looting>(who).filter(|l| l.from == from) {
        match item {
            Some(id) => looting.wanted.push(id),
            None => looting.all = true,
        }
        return;
    }
    world.entity_mut(who).remove::<Looting>();
    let Some(fallen) = by_id(world, from) else {
        return;
    };
    let places = (world.get::<Position>(who), world.get::<Position>(fallen));
    let (Some(&at), Some(&from_at)) = places else {
        return;
    };
    world.entity_mut(who).insert(Looting {
        from,
        wanted: item.into_iter().collect(),
        all: item.is_none(),
        left: 0,
        total: 0,
        at,
        from_at,
    });
}

/// Whom `looting` still takes from: `None` when it is broken off.
fn still(world: &World, who: Entity, looting: &Looting) -> Option<Entity> {
    let from = by_id(world, looting.from)?;
    let stays = |e, at: Position| world.get::<Position>(e) == Some(&at);
    let ok = stays(who, looting.at)
        && stays(from, looting.from_at)
        && in_reach(world, who, &looting.from_at)
        && !is_downed(world, who)
        && may_loot(world, who, from);
    ok.then_some(from)
}

/// One tick of `who`'s looting: what was being taken off comes away once its
/// time is up, then all that takes no time, up to the next that does.
fn progress(world: &mut World, who: Entity) {
    let Some(mut looting) = world.entity_mut(who).take::<Looting>() else {
        return;
    };
    let Some(from) = still(world, who, &looting) else {
        return;
    };
    if looting.left > 1 {
        looting.left -= 1;
        world.entity_mut(who).insert(looting);
        return;
    }
    let mut ready = looting.left == 1;
    while let Some(item) = next(world, from, &looting) {
        let ticks = ticks(world, from, item);
        if ticks > 0 && !ready {
            (looting.left, looting.total) = (ticks, ticks);
            world.entity_mut(who).insert(looting);
            return;
        }
        ready = false;
        looted(world, who, from, item);
        if !take(world, who, from, item) {
            return;
        }
    }
}

/// Take `item` off `from`: to `who` as far as they have room, the rest onto
/// the floor. False when it does not come away.
fn take(world: &mut World, who: Entity, from: Entity, item: Entity) -> bool {
    let Some(&at) = world.get::<Position>(from) else {
        return false;
    };
    let Ok(item) = rules::put_down(world, from, item, u16::MAX, at) else {
        return false;
    };
    let _ = rules::pick_up(world, who, item, u16::MAX);
    true
}

#[cfg(test)]
mod tests;
