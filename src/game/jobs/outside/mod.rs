//! Work only someone in a suit can do: out on the hull, or in a room without
//! air. While there is some, crew fetch a suit, a helmet and an oxygen tank,
//! go out through an airlock ([`crate::game::spacewalk::through_lock`]), do
//! it, and come back in and put the gear away when it is done or their
//! oxygen runs low. Numbers in `spacewalk.ron`.
//!
//! The work is the board's ([`suit_jobs`]): blueprints to bring things to
//! and sites to work on. Whoever is out takes no other, and with none left
//! clears up what lies loose out there before coming in. Nothing is closed
//! that is somebody's only way in ([`way_in`]).

pub(crate) mod way_in;

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use super::board::suit_jobs;
use super::stacks::nearest_item;
use super::{arms, carried as in_hand, job_cost, job_work, tidy, JobAssignment, JobKind, Load};
use crate::game::allegiance::allegiance_of;
use crate::game::defence::alarm;
use crate::game::defs::{Defs, TileDef};
use crate::game::equipment::{carried, rules, EquipSlot, Equipment, StorageUnit};
use crate::game::grid::Grids;
use crate::game::medical::gear::{tank_gas, worn};
use crate::game::medical::hazard::safe_unsuited;
use crate::game::pathfinding::{find_nearest_out, MAX_SEARCH_NODES};
use crate::game::pawn_orders::steps_to;
use crate::game::persist_index::by_id;
use crate::game::schedule::TickCount;
use crate::game::world::{Item, Path, PersistId, Position};
use crate::game::{read, skills, storage};

/// How many of the jobs someone is looked for, or someone out there looks
/// at, each time.
const TRIES: usize = 3;

/// Someone suited up for work outside, or on their way to it. Saved.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outing {
    /// The gear they fetched, by `PersistId`: put away again after.
    pub taken: Vec<u64>,
    /// What they took off for it: worn again after.
    pub off: Vec<u64>,
    /// They are done, and come in.
    pub coming_in: bool,
}

/// See to those out already, and send another of `free` when there is work.
/// Whoever is out is taken off `free`.
pub(super) fn assign(world: &mut World, grids: &Grids, free: &mut Vec<Entity>) {
    let def = world.resource::<Defs>().spacewalk;
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    let looks = tick.is_multiple_of(def.look_ticks);
    let is_out = |world: &World, who: Entity| world.get::<Outing>(who).is_some();
    let waiting: Vec<Entity> = free
        .iter()
        .copied()
        .filter(|&who| is_out(world, who))
        .collect();
    free.retain(|who| !waiting.contains(who));
    for who in waiting {
        if world.get::<Outing>(who).is_some_and(|o| o.coming_in) {
            come_in(world, grids, who);
        } else if looks {
            go_on(world, grids, who);
        }
    }
    if !looks || free.is_empty() || read::with::<Outing>(world).count() >= def.out_at_most {
        return;
    }
    let work = suit_jobs(world, grids);
    if work.is_empty() {
        return;
    }
    // Others get their turn if nobody can reach the first.
    let turn = usize::try_from(tick / def.look_ticks).unwrap_or(0) % work.len();
    let tried = work.iter().cycle().skip(turn).take(TRIES.min(work.len()));
    let sent = tried
        .copied()
        .find_map(|job| whom(world, grids, &job, free));
    if let Some(who) = sent {
        free.retain(|&f| f != who);
        world.entity_mut(who).insert(Outing::default());
        go_on(world, grids, who);
    }
}

/// Those of `off`, whose shift is over, who are out or were getting ready to
/// go: they come in and put the gear away, and are taken off `off`.
pub(super) fn call_in(world: &mut World, grids: &Grids, off: &mut Vec<Entity>) {
    off.retain(|&who| {
        let Some(mut outing) = world.get_mut::<Outing>(who) else {
            return true;
        };
        outing.coming_in = true;
        come_in(world, grids, who);
        false
    });
}

/// Whether `who`, with no job just now, waits for one out there or is on
/// their way in, so their routine stays out of it. Not while the alarm is on.
pub(super) fn holds(world: &World, who: Entity) -> bool {
    world.get::<Outing>(who).is_some() && !alarm(world)
}

/// Of `free`, who goes out for `job`: the most skilled at it who can get the
/// gear and get there, then the lowest `PersistId`.
fn whom(world: &World, grids: &Grids, job: &JobKind, free: &[Entity]) -> Option<Entity> {
    let work = job_work(world, job);
    let able = |who: Entity| {
        allegiance_of(world, who).is_player()
            && work.is_none_or(|w| skills::may_take(world, who, w))
    };
    let mut order: Vec<Entity> = free.iter().copied().filter(|&who| able(who)).collect();
    let level = |who| work.map_or(0, |w| skills::work_level(world, who, w));
    order.sort_by_key(|&who| std::cmp::Reverse(level(who)));
    let who = order.into_iter().find(|&who| {
        let here = world.get::<Position>(who).copied();
        let safe = here.is_some_and(|at| safe_unsuited(world.resource(), grids, at));
        safe && !matches!(gear(world, grids, who), Gear::Lacking)
    })?;
    let here = *world.get::<Position>(who)?;
    steps_to(world.resource(), grids, here, job.place(), true).map(|_| who)
}

/// What someone lacks before they can go out.
enum Gear {
    Ready,
    Fetch(Load),
    /// There is no suit, helmet or full enough tank to be had, or theirs
    /// runs low.
    Lacking,
}

/// How full `tank` is, in percent.
fn full(world: &World, tank: Entity) -> u32 {
    let kind = world.get::<Item>(tank).map(|i| i.item_type_id);
    let def = kind.and_then(|k| world.resource::<Defs>().item(k));
    let capacity = def.map_or(0, |d| u64::from(d.gas_capacity)).max(1);
    u32::try_from(tank_gas(world, tank).total() * 100 / capacity).unwrap_or(u32::MAX)
}

fn gear(world: &World, grids: &Grids, who: Entity) -> Gear {
    let defs = world.resource::<Defs>();
    let def = defs.spacewalk;
    let (Some(&here), Some(equipment)) = (world.get::<Position>(who), world.get::<Equipment>(who))
    else {
        return Gear::Lacking;
    };
    let kind = |item: Entity| world.get::<Item>(item).map(|i| i.item_type_id);
    let seals = |slot| {
        let on = equipment
            .get(slot)
            .and_then(kind)
            .and_then(|k| defs.item(k));
        on.is_some_and(|d| d.protection.seals)
    };
    let tank = worn(world, who).tank;
    if tank.is_some_and(|t| full(world, t) <= def.turn_back_percent) {
        return Gear::Lacking;
    }
    let wants = [
        (!seals(EquipSlot::OuterSuit)).then_some(def.suit),
        (!seals(EquipSlot::Head)).then_some(def.helmet),
        tank.is_none().then_some(def.tank),
    ];
    let taken = arms::named_by_jobs(world);
    let find = |wanted: u16| {
        let fits = |item: Entity| {
            kind(item) == Some(wanted)
                && (wanted != def.tank || full(world, item) >= def.set_out_percent)
                && world
                    .get::<PersistId>(item)
                    .is_some_and(|id| !taken.contains(&id.0))
        };
        let (source, item) = nearest_item(world, grids, fits, here)?;
        let count = 1;
        Some(Load {
            source,
            item,
            count,
        })
    };
    // All of it must be there before anyone sets out for any.
    let mut first = None;
    for wanted in wants.into_iter().flatten() {
        match find(wanted) {
            Some(load) => first = first.or(Some(load)),
            None => return Gear::Lacking,
        }
    }
    first.map_or(Gear::Ready, Gear::Fetch)
}

/// What `who` does next: fetch what they lack, take a job out there, or
/// come in.
fn go_on(world: &mut World, grids: &Grids, who: Entity) {
    let job = match gear(world, grids, who) {
        Gear::Fetch(load) => make_room(world, who, load.item).then_some(JobKind::Arm { load }),
        Gear::Ready => next_job(world, grids, who),
        Gear::Lacking => None,
    };
    if let Some(job) = job {
        world.entity_mut(who).insert(JobAssignment::new(job));
        return;
    }
    if let Some(mut outing) = world.get_mut::<Outing>(who) {
        outing.coming_in = true;
    }
    come_in(world, grids, who);
}

/// Free `who`'s hands, one at a time, until they can pick up the `gear` with
/// this `PersistId`: into a bag, else onto the floor. Whether they can now.
fn make_room(world: &mut World, who: Entity, gear: u64) -> bool {
    let Some(gear) = by_id(world, gear) else {
        return false;
    };
    let fits = |world: &World| rules::pickup_room(world, who, gear) > 0;
    let held = |world: &World| -> Vec<Entity> {
        let hands = world.get::<Equipment>(who).into_iter();
        hands
            .flat_map(Equipment::filled)
            .filter(|(slot, _)| slot.is_hand())
            .map(|(_, item)| item)
            .collect()
    };
    for item in held(world) {
        if fits(world) {
            break;
        }
        arms::put_by(world, who, item);
        if held(world).contains(&item) {
            let _ = rules::drop_item(world, who, item, u16::MAX);
        }
    }
    fits(world)
}

/// The job for `who`, suited up: a site before anything is brought, the
/// nearest first; with none, something loose out there to bring in.
fn next_job(world: &World, grids: &Grids, who: Entity) -> Option<JobKind> {
    let here = *world.get::<Position>(who)?;
    let away = |job: &JobKind| {
        let at = job.place();
        let far = u32::from(at.x.abs_diff(here.x)) + u32::from(at.y.abs_diff(here.y));
        let hauled = !matches!(job, JobKind::WorkSite { .. });
        (hauled, (at.grid, at.z) != (here.grid, here.z), far)
    };
    let mut jobs = suit_jobs(world, grids);
    jobs.sort_by_key(away);
    let reaches = |job: &JobKind| {
        let start = job.start();
        let on = job.place() == start
            || steps_to(world.resource(), grids, start, job.place(), true).is_some();
        on && job_cost(world, grids, who, job).is_some()
    };
    let found = jobs.into_iter().take(TRIES).find(reaches);
    found.or_else(|| tidy::from_outside(world, grids).filter(|job| reaches(job)))
}

/// `who` has the `item` they went for: wear it, and go for the next.
pub(super) fn put_on(world: &mut World, grids: &Grids, who: Entity, item: u64) {
    let it = carried::find_by_id(world, who, item).map(|c| c.item);
    super::abort(world, who);
    let Some(it) = it else {
        return;
    };
    let mut outing = world.get::<Outing>(who).cloned().unwrap_or_default();
    if !outing.taken.contains(&item) {
        outing.taken.push(item);
    }
    let defs = world.resource::<Defs>();
    let def = defs.spacewalk;
    let kind = world.get::<Item>(it).map(|i| i.item_type_id);
    let slot = match kind {
        Some(k) if k == def.suit => EquipSlot::OuterSuit,
        Some(k) if k == def.helmet => EquipSlot::Head,
        _ => EquipSlot::SuitStorage,
    };
    // What is there already comes off, into a bag if it fits in one.
    let old = world.get::<Equipment>(who).and_then(|e| e.get(slot));
    if let Some(old) = old {
        outing
            .off
            .extend(world.get::<PersistId>(old).map(|id| id.0));
        arms::put_by(world, who, old);
        if world.get::<Equipment>(who).and_then(|e| e.get(slot)) == Some(old) {
            let _ = rules::drop_item(world, who, old, u16::MAX);
        }
    }
    let on = rules::equip(world, who, it, slot).is_ok();
    // No use to them, then: they give it up and put it away.
    outing.coming_in |= !on;
    world.entity_mut(who).insert(outing);
    if on {
        go_on(world, grids, who);
    }
}

/// Bring `who` in to where nobody needs a suit, then have them take off and
/// put away what they fetched, a thing at a time.
fn come_in(world: &mut World, grids: &Grids, who: Entity) {
    let Some(&here) = world.get::<Position>(who) else {
        return;
    };
    let defs = world.resource::<Defs>();
    let inside = |at: Position| way_in::is_inside(defs, grids, at);
    if !inside(here) {
        if world.get::<Path>(who).is_some_and(|p| p.0.is_empty()) {
            let way = find_nearest_out(grids, defs, here, MAX_SEARCH_NODES, inside);
            if let (Some(way), Some(mut path)) = (way, world.get_mut::<Path>(who)) {
                path.0 = way;
            }
        }
        return;
    }
    if let Some(mut path) = world.get_mut::<Path>(who) {
        path.0.clear();
    }
    let Some(outing) = world.get::<Outing>(who).cloned() else {
        return;
    };
    // The tank first: a suit that comes off drops what hangs on it.
    let taken: Vec<u64> = outing.taken.iter().rev().copied().collect();
    if arms::take_off(world, who, &taken) {
        if !refill(world, grids, who, &taken) {
            in_hand::stow(world, grids, &mut vec![who]);
        }
        return;
    }
    for id in outing.off {
        let Some(old) = carried::find_by_id(world, who, id).map(|c| c.item) else {
            continue;
        };
        let kind = world.get::<Item>(old).map(|i| i.item_type_id);
        let def = kind.and_then(|k| world.resource::<Defs>().item(k));
        let slots = def.map(|d| d.slots.clone()).unwrap_or_default();
        let _ = slots
            .into_iter()
            .any(|slot| rules::equip(world, who, old, slot).is_ok());
    }
    world.entity_mut(who).remove::<Outing>();
}

/// Send `who` with the tank of `taken` in their hands, no longer full, to
/// the nearest machine that fills it and has room. Whether they go.
fn refill(world: &mut World, grids: &Grids, who: Entity, taken: &[u64]) -> bool {
    let tank = world.resource::<Defs>().spacewalk.tank;
    let Some(&here) = world.get::<Position>(who) else {
        return false;
    };
    let held = in_hand::in_hands(world, who)
        .into_iter()
        .find(|&(item, id)| {
            let kind = world.get::<Item>(item).map(|i| i.item_type_id);
            taken.contains(&id) && kind == Some(tank) && full(world, item) < 100
        });
    let Some((item, id)) = held else {
        return false;
    };
    let fills = |def: Option<&TileDef>| def.is_some_and(|d| d.tank_fill > 0);
    let near = read::with::<StorageUnit>(world)
        .filter(|(e, _)| fills(storage::unit_def(world, e.id())))
        .filter_map(|(e, _)| Some((e.id(), *e.get::<Position>()?)))
        .filter(|&(unit, at)| {
            grids.get(at.grid).is_some_and(|g| g.owner.is_player())
                && storage::can_be_used(world, grids, unit)
                && rules::fits_in(world, who, item, unit)
        })
        .filter_map(|(_, at)| {
            let steps = steps_to(world.resource(), grids, here, at, false)?;
            Some((steps, (at.grid, at.z, at.y, at.x), at))
        })
        .min_by_key(|&(steps, order, _)| (steps, order));
    let Some((.., target)) = near else {
        return false;
    };
    let job = JobKind::HaulToStockpile {
        item: id,
        count: 1,
        source: here,
        target,
    };
    in_hand::deliver(world, who, item, job)
}

#[cfg(test)]
mod tests;
