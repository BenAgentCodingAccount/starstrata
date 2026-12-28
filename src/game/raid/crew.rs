//! What raiders do aboard, besides shooting: robbers go for what is worth
//! most, and when they have it, or it gets too hot, all of them go back to
//! their craft. They get orders as anyone does
//! ([`crate::game::pawn_orders`]).

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::{craft, entry, raids, Aim, Raid, Raids, Stage};
use crate::game::allegiance::allegiance_of;
use crate::game::breach::{charge, is_tool, order::can};
use crate::game::defs::Defs;
use crate::game::equipment::{carried, rules, Contents, EquipSlot, Equipment, StorageUnit};
use crate::game::grid::Grids;
use crate::game::guns::ammo;
use crate::game::medical::is_downed;
use crate::game::pawn_orders::{OrderQueue, PawnOrder};
use crate::game::people::people;
use crate::game::persist_index::by_id;
use crate::game::read;
use crate::game::world::{Item, PersistId, Position};
use crate::game::worth::stack_worth;

/// Within this many tiles of the way in they wait for their craft.
const WAIT_NEAR: u16 = 3;

/// What a raider is about, for the combat AI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    /// Shoots only at the armed.
    Robber,
    /// Shoots at everyone.
    Killer,
    /// Runs for the craft, and shoots from inside it, at the unarmed too
    /// only if `kills`.
    Leaving { kills: bool },
    /// Not in yet: stays put while one of them breaks through, and shoots as
    /// those leaving do.
    Waiting { kills: bool },
}

/// The part the person with `PersistId` `id` has in a raid, if any.
pub(crate) fn role(world: &World, id: u64) -> Option<Role> {
    let raid = raids(world).iter().find(|r| r.crew.contains(&id))?;
    Some(match (raid.stage, raid.aim) {
        (Stage::Fetching { .. } | Stage::Leaving { .. } | Stage::Away { .. }, aim) => {
            Role::Leaving {
                kills: aim == Aim::Kill,
            }
        }
        (Stage::Crossing { .. } | Stage::Breaching { .. }, aim) => Role::Waiting {
            kills: aim == Aim::Kill,
        },
        (_, Aim::Rob) => Role::Robber,
        (_, Aim::Kill) => Role::Killer,
    })
}

/// Those of the raid still up.
pub(super) fn up(world: &World, raid: &Raid) -> Vec<Entity> {
    let ids = raid.crew.iter().filter_map(|&id| by_id(world, id));
    ids.filter(|&who| !is_downed(world, who)).collect()
}

pub(super) fn any_up(world: &World, raid: &Raid) -> bool {
    !up(world, raid).is_empty()
}

pub(super) fn is_in_craft(world: &World, raid: &Raid, who: Entity) -> bool {
    world
        .get::<Position>(who)
        .is_some_and(|at| at.grid == raid.ship)
}

pub(super) fn any_in_craft(world: &World, raid: &Raid) -> bool {
    let up = up(world, raid);
    up.iter().any(|&who| is_in_craft(world, raid, who))
}

/// Whether any of them still up is on the hull they came for, or in it.
pub(super) fn any_across(world: &World, grids: &Grids, raid: &Raid) -> bool {
    let root = grids.docks.root(raid.link.parent.grid);
    let up = up(world, raid);
    let mut places = up.iter().filter_map(|&who| world.get::<Position>(who));
    places.any(|at| grids.docks.root(at.grid) == root)
}

/// Whether they have what they came for, or half of them (killers: three in
/// four) are down.
pub(super) fn is_done(world: &World, grids: &Grids, raid: &Raid) -> bool {
    let up = up(world, raid);
    let (all, left) = (raid.crew.len(), up.len());
    match raid.aim {
        Aim::Rob => {
            left * 2 <= all
                || raid.crew.iter().all(|&id| {
                    let gone = by_id(world, id).is_none_or(|who| is_downed(world, who));
                    gone || raid.sated.contains(&id)
                })
        }
        Aim::Kill => left * 4 <= all || !anyone_up(world, grids, raid),
    }
}

/// Whether any of the player's people aboard is still up.
fn anyone_up(world: &World, grids: &Grids, raid: &Raid) -> bool {
    let root = grids.docks.root(raid.link.parent.grid);
    people(world)
        .filter(|e| allegiance_of(world, e.id()).is_player() && !is_downed(world, e.id()))
        .filter_map(|e| e.get::<Position>())
        .any(|at| grids.docks.root(at.grid) == root)
}

/// The bag a raider puts loot in.
fn bag(world: &World, who: Entity) -> Option<Entity> {
    world.get::<Equipment>(who)?.get(EquipSlot::Back)
}

/// What is in `who`'s bag besides what they break in with, and rounds.
fn loot(world: &World, who: Entity) -> Vec<Entity> {
    let inside = bag(world, who).map_or(&[][..], |bag| carried::contents(world, bag));
    let gear = |item: Entity| is_tool(world, item) || ammo::clip_def(world, item).is_some();
    let loot = inside.iter().copied().filter(|&item| !gear(item));
    loot.collect()
}

/// A robber with no armed enemy in sight and no orders goes for the stack
/// worth most to them: by what they could take of it, less the farther off
/// it is. With enough, or nothing left they would take, they wait in the
/// craft.
pub(crate) fn rob(world: &mut World, grids: &Grids, who: Entity, id: u64) {
    if world.get::<OrderQueue>(who).is_some() {
        return;
    }
    let is_theirs = |r: &Raid| r.crew.contains(&id);
    let Some(i) = raids(world).iter().position(is_theirs) else {
        return;
    };
    let raid = &raids(world)[i];
    if !matches!(raid.stage, Stage::Aboard { .. }) {
        return;
    }
    let enough = usize::from(world.resource::<Defs>().threats.raid.loot_stacks);
    let has = match bag(world, who) {
        Some(_) => loot(world, who).len(),
        None => enough,
    };
    let wanted = !raid.sated.contains(&id) && has < enough;
    let loot = wanted.then(|| best_loot(world, grids, raid, who)).flatten();
    if let Some((item, from)) = loot {
        world.resource_mut::<Raids>().here[i].tried.push(item);
        return order(world, who, PawnOrder::PickUp { item, from });
    }
    let raid = &mut world.resource_mut::<Raids>().here[i];
    if !raid.sated.contains(&id) {
        raid.sated.push(id);
    }
    let raid = raid.clone();
    send_back(world, grids, &raid, who, id);
}

/// The stack `who` would go for, lying or stored on one of the player's
/// grids docked together with the craft, and where.
fn best_loot(world: &World, grids: &Grids, raid: &Raid, who: Entity) -> Option<(u64, Position)> {
    let here = *world.get::<Position>(who)?;
    let docks = &grids.docks;
    let root = docks.root(raid.link.parent.grid);
    let ours = |at: Position| {
        let owner = grids.get(at.grid).map(|g| g.owner);
        owner.is_some_and(|o| o.is_player()) && docks.root(at.grid) == root
    };
    let lying = read::with::<Item>(world)
        .filter_map(|(e, _)| Some((e.id(), *e.get::<Position>()?)))
        .filter(|&(_, at)| ours(at));
    let stored = read::with::<StorageUnit>(world)
        .filter_map(|(e, _)| Some((e.get::<Contents>()?, *e.get::<Position>()?)))
        .filter(|&(_, at)| ours(at))
        .flat_map(|(inside, at)| inside.0.iter().map(move |&item| (item, at)));
    let (hx, hy) = docks.to_root_tile(here.grid, i32::from(here.x), i32::from(here.y));
    lying
        .chain(stored)
        .filter_map(|(item, at)| {
            let id = world.get::<PersistId>(item)?.0;
            if raid.tried.contains(&id) {
                return None;
            }
            let count = world.get::<Item>(item)?.stack_count.max(1);
            let room = rules::pickup_room(world, who, item);
            let worth = stack_worth(world, item) * u64::from(room.min(count)) / u64::from(count);
            let (x, y) = docks.to_root_tile(at.grid, i32::from(at.x), i32::from(at.y));
            let far = u64::from(hx.abs_diff(x) + hy.abs_diff(y));
            let score = worth * 1000 / (far + 20);
            (score > 0).then_some((score, std::cmp::Reverse(id), at))
        })
        .max_by_key(|&(score, id, _)| (score, id))
        .map(|(_, id, at)| (id.0, at))
}

/// The first of them who has a charge or a cutter breaks through the way in,
/// from the craft or, having drifted over, from outside. False when nobody
/// can.
pub(super) fn breach(world: &mut World, grids: &Grids, raid: &Raid) -> bool {
    let at = raid.link.parent.position();
    if charge::on(world, at).is_some() {
        return true;
    }
    let docked = grids.docks.parent_link(raid.ship).is_some();
    let able = up(world, raid)
        .into_iter()
        .find(|&who| (docked || !is_in_craft(world, raid, who)) && can(world, grids, who, at));
    let Some(who) = able else {
        return false;
    };
    send(world, who, PawnOrder::Breach { at });
    true
}

/// Send everyone still up back into the craft. Whether any are still out.
pub(super) fn go_back(world: &mut World, grids: &Grids, raid: &Raid) -> bool {
    let mut out = false;
    for &id in &raid.crew {
        let who = by_id(world, id).filter(|&who| !is_downed(world, who));
        if let Some(who) = who {
            out |= send_back(world, grids, raid, who, id);
        }
    }
    out
}

/// Send `who` to their place in the craft, or while it is not docked to
/// inside the way in. Whether they are still out.
fn send_back(world: &mut World, grids: &Grids, raid: &Raid, who: Entity, id: u64) -> bool {
    if is_in_craft(world, raid, who) {
        return false;
    }
    if grids.docks.parent_link(raid.ship).is_none() {
        let inside = entry::inner(&raid.link.parent);
        let there = |at: &Position| {
            let far = at.x.abs_diff(inside.x).max(at.y.abs_diff(inside.y));
            (at.grid, at.z) == (inside.grid, inside.z) && far <= WAIT_NEAR
        };
        if !world.get::<Position>(who).is_some_and(there) {
            send(world, who, PawnOrder::Move(inside));
        }
        return true;
    }
    // The first aboard go farthest in, out of the way of the rest.
    let place = raid.crew.iter().position(|&c| c == id).unwrap_or(0);
    let (x, y) = craft::PLACES[raid.crew.len() - 1 - place];
    send(
        world,
        who,
        PawnOrder::Move(Position::new(raid.ship, x, y, 0)),
    );
    true
}

/// Give `who` this one order, unless they are at it.
fn send(world: &mut World, who: Entity, to: PawnOrder) {
    let queue = world.get::<OrderQueue>(who);
    if queue.and_then(|q| q.orders.front()) != Some(&to) {
        order(world, who, to);
    }
}

/// Give `who` this one order in place of any other.
fn order(world: &mut World, who: Entity, order: PawnOrder) {
    world.entity_mut(who).insert(OrderQueue::of(order));
}

/// What the loot in the craft is worth.
pub(super) fn worth_in_craft(world: &World, raid: &Raid) -> u64 {
    let ids = raid.crew.iter().filter_map(|&id| by_id(world, id));
    ids.filter(|&who| is_in_craft(world, raid, who))
        .flat_map(|who| loot(world, who))
        .map(|item| stack_worth(world, item))
        .sum()
}
