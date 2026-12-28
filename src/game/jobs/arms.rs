//! Taking up arms and putting them away again: a gun with ammunition for
//! it, spare ammunition, a vest and a helmet, fetched one after the other
//! ([`crate::game::defence`] says who and when).

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::board::SUPPLY_LOOK_TICKS;
use super::care::{can_be_sent, give, is_caring};
use super::stacks::nearest_item;
use super::{abort, hurt_by_air, JobAssignment, JobKind, Load};
use crate::game::allegiance::allegiance_of;
use crate::game::defence::{alarm, wants_arms, UnderArms};
use crate::game::defs::{Defs, GunFeed};
use crate::game::equipment::{carried, rules, Contents, Equipment, Location};
use crate::game::grid::Grids;
use crate::game::guns::{ammo, stance, Stance};
use crate::game::medical::is_lying;
use crate::game::orders::give_next_tick;
use crate::game::schedule::TickCount;
use crate::game::world::{Item, PersistId, PlayerCommand, Position};

/// Send those of `people` who should be armed to fetch what they lack;
/// whoever goes is taken off `free`. With the alarm on nobody is left free
/// for other work.
pub(super) fn assign(world: &mut World, grids: &Grids, people: &[Entity], free: &mut Vec<Entity>) {
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    if tick.is_multiple_of(SUPPLY_LOOK_TICKS) {
        for &who in people {
            if !wants_arms(world, who) || !can_go(world, grids, who) {
                continue;
            }
            match next(world, grids, who) {
                Some(load) => {
                    free.retain(|&f| f != who);
                    give(world, who, JobKind::Arm { load });
                }
                None => fitted(world, who),
            }
        }
    }
    if alarm(world) {
        free.retain(|&who| !allegiance_of(world, who).is_player());
    }
}

/// Whether what `who` fetches is for taking up arms, not to go outside in.
pub(super) fn is_wanted(world: &World, who: Entity) -> bool {
    world.get::<super::outside::Outing>(who).is_none() || wants_arms(world, who)
}

/// Whether `who` can leave what they do for it.
fn can_go(world: &World, grids: &Grids, who: Entity) -> bool {
    let job = world.get::<JobAssignment>(who).map(|a| a.job);
    let busy = matches!(
        job,
        Some(JobKind::Arm { .. } | JobKind::FightFire { .. } | JobKind::LieDown { .. })
    );
    let here = world.get::<Position>(who).copied();
    allegiance_of(world, who).is_player()
        && !busy
        && can_be_sent(world, who)
        && !is_caring(world, who)
        && !is_lying(world, who)
        && here.is_some_and(|here| !hurt_by_air(world, grids, who, here))
}

/// `who` has all there is to get.
fn fitted(world: &mut World, who: Entity) {
    let mut under = world.get::<UnderArms>(who).cloned().unwrap_or_default();
    under.fitted = true;
    world.entity_mut(who).insert(under);
}

fn kind_of(world: &World, item: Entity) -> Option<u16> {
    world.get::<Item>(item).map(|i| i.item_type_id)
}

/// What `gun` (an item kind) is loaded with.
fn feed(defs: &Defs, gun: u16) -> Option<GunFeed> {
    defs.item(gun).and_then(|d| d.gun.as_ref()).map(|g| g.feed)
}

/// Whether `item` is something to load the gun kind with that `feed`s, with
/// something in it.
fn feeds(world: &World, item: Entity, feed: GunFeed) -> bool {
    match feed {
        GunFeed::Clip { item: clip } => {
            kind_of(world, item) == Some(clip) && ammo::rounds(world, item).is_some_and(|n| n > 0)
        }
        GunFeed::Loose { item: round, .. } => kind_of(world, item) == Some(round),
        GunFeed::Own { .. } => false,
    }
}

/// The next thing `who` should fetch: a gun there is ammunition for, armour
/// (while a hand is still free to take it), then ammunition. `None` when
/// nothing is missing that can be had.
fn next(world: &World, grids: &Grids, who: Entity) -> Option<Load> {
    let here = *world.get::<Position>(who)?;
    let defs = world.resource::<Defs>();
    let rules = &defs.handling.alarm;
    let taken = named_by_jobs(world);
    let has = carried::carried(world, who);
    let find = |wanted: &dyn Fn(Entity) -> bool| {
        let free = |item: Entity| {
            wanted(item)
                && world
                    .get::<PersistId>(item)
                    .is_some_and(|id| !taken.contains(&id.0))
                && rules::pickup_room(world, who, item) > 0
        };
        let (source, item) = nearest_item(world, grids, free, here)?;
        Some(Load {
            source,
            item,
            count: 1,
        })
    };
    let own = has
        .iter()
        .find(|c| is_shooter(world, c.item))
        .and_then(|c| kind_of(world, c.item));
    let Some(gun) = own else {
        return rules.guns.iter().find_map(|&gun| {
            let feed = feed(defs, gun)?;
            let to_be_had = matches!(feed, GunFeed::Own { .. })
                || has.iter().any(|c| feeds(world, c.item, feed))
                || find(&|item| feeds(world, item, feed)).is_some();
            to_be_had.then(|| find(&|item| kind_of(world, item) == Some(gun)))?
        });
    };
    let worn = world.get::<Equipment>(who)?;
    let armour = rules.armour.iter().find_map(|&armour| {
        let mut slots = defs.item(armour)?.slots.iter();
        let bare = slots.all(|&slot| worn.get(slot).is_none());
        bare.then(|| find(&|item| kind_of(world, item) == Some(armour)))?
    });
    if armour.is_some() {
        return armour;
    }
    let feed = feed(defs, gun)?;
    let spare = has.iter().filter(|c| feeds(world, c.item, feed)).count();
    let wanted = match feed {
        GunFeed::Own { .. } => 0,
        GunFeed::Loose { .. } => 1,
        GunFeed::Clip { .. } => usize::from(rules.magazines),
    };
    if spare >= wanted {
        return None;
    }
    let count = match feed {
        GunFeed::Loose { .. } => u16::MAX,
        _ => 1,
    };
    find(&|item| feeds(world, item, feed)).map(|load| Load { count, ..load })
}

/// The stacks people are already on their way for.
pub(super) fn named_by_jobs(world: &World) -> Vec<u64> {
    crate::game::read::with::<JobAssignment>(world)
        .filter_map(|(_, a)| a.job.fetches().map(|(_, item)| item))
        .collect()
}

/// `who` has the `item` they went for: wear it, take it in hand or put it
/// by, then go for the next.
pub(super) fn take_up(world: &mut World, grids: &Grids, who: Entity, item: u64) {
    let Some(it) = carried::find_by_id(world, who, item).map(|c| c.item) else {
        return abort(world, who);
    };
    let mut under = world.get::<UnderArms>(who).cloned().unwrap_or_default();
    if !under.taken.contains(&item) {
        under.taken.push(item);
    }
    world.entity_mut(who).insert(under);
    if is_shooter(world, it) {
        in_hand(world, who, it);
    } else if !wear(world, who, it) {
        put_by(world, who, it);
    }
    match next(world, grids, who) {
        Some(load) => give(world, who, JobKind::Arm { load }),
        None => {
            fitted(world, who);
            abort(world, who);
            ready(world, who);
        }
    }
}

/// Wear `item`, if it is armour with its place free.
fn wear(world: &mut World, who: Entity, item: Entity) -> bool {
    let defs = world.resource::<Defs>();
    let armour = kind_of(world, item).filter(|k| defs.handling.alarm.armour.contains(k));
    let slots = armour.and_then(|k| defs.item(k)).map(|d| d.slots.clone());
    let mut slots = slots.unwrap_or_default().into_iter();
    slots.any(|slot| rules::equip(world, who, item, slot).is_ok())
}

/// Whether `item` is a gun to fight with, not a cutter.
fn is_shooter(world: &World, item: Entity) -> bool {
    ammo::gun_def(world, item).is_some_and(|g| !g.cutter)
}

/// `who`, with no gun they can shoot in hand, draws one they carry.
pub(crate) fn draw(world: &mut World, who: Entity) {
    let ready =
        |c: &carried::Carried| is_shooter(world, c.item) && ammo::has_ammo_for(world, who, c.item);
    let found = carried::carried(world, who).into_iter().find(ready);
    if let Some(gun) = found {
        in_hand(world, who, gun.item);
    }
}

/// Have `gun` in the active hand, whatever was there put by.
pub(crate) fn in_hand(world: &mut World, who: Entity, gun: Entity) {
    let Some(active) = world.get::<Equipment>(who).map(|e| e.active.slot()) else {
        return;
    };
    let held = world.get::<Equipment>(who).and_then(|e| e.get(active));
    if held == Some(gun) {
        return;
    }
    if world
        .get::<Equipment>(who)
        .is_some_and(|e| e.get(e.active.other().slot()) == Some(gun))
    {
        let _ = rules::swap_hands(world, who);
        return;
    }
    if let Some(held) = held {
        put_by(world, who, held);
        if carried::find(world, who, held).is_some_and(|c| c.at == Location::Worn(active)) {
            let _ = rules::drop_item(world, who, held, u16::MAX);
        }
    }
    let _ = rules::equip(world, who, gun, active);
}

/// Put `item` into a bag or belt they wear, if it fits in one; else it
/// stays where it is.
pub(super) fn put_by(world: &mut World, who: Entity, item: Entity) {
    let Some(equipment) = world.get::<Equipment>(who) else {
        return;
    };
    let bags: Vec<u64> = equipment
        .filled()
        .filter(|&(slot, bag)| !slot.is_hand() && world.get::<Contents>(bag).is_some())
        .filter_map(|(_, bag)| Some(world.get::<PersistId>(bag)?.0))
        .collect();
    let _ = bags
        .into_iter()
        .any(|bag| rules::store(world, who, item, bag).is_ok());
}

/// Free the other hand and take hold of the gun with both, if it isn't
/// already.
fn ready(world: &mut World, who: Entity) {
    let Some(equipment) = world.get::<Equipment>(who) else {
        return;
    };
    if let Some(other) = equipment.get(equipment.active.other().slot()) {
        put_by(world, who, other);
    }
    let gun = stance::gun_in_hand(world, who);
    let empty = gun.is_some_and(|gun| !ammo::can_shoot(world, gun));
    let one_handed = world.get::<Stance>(who).is_none_or(|s| !s.wielded);
    let load = empty.then_some(PlayerCommand::Reload);
    let wield = (gun.is_some() && one_handed).then_some(PlayerCommand::Wield);
    give_next_tick(world, who, load.into_iter().chain(wield));
}

/// Those of `free` told to stand down take what they fetched back out, a
/// thing at a time, and put it away as they do materials
/// ([`super::carried::stow`]); with nothing left of it they are done.
/// Whoever goes is taken off `free`.
pub(super) fn put_away(world: &mut World, grids: &Grids, free: &mut Vec<Entity>) {
    let down =
        |world: &World, who: Entity| world.get::<UnderArms>(who).is_some_and(|u| u.stand_down);
    let mut going: Vec<Entity> = free.iter().copied().filter(|&w| down(world, w)).collect();
    if going.is_empty() {
        return;
    }
    going.retain(|&who| {
        let taken = world.get::<UnderArms>(who).map(|u| u.taken.clone());
        let some_left = take_off(world, who, &taken.unwrap_or_default());
        if !some_left {
            world.entity_mut(who).remove::<UnderArms>();
        }
        some_left
    });
    let before = going.clone();
    super::carried::stow(world, grids, &mut going);
    free.retain(|who| !before.contains(who) || going.contains(who));
}

/// Have one of the `taken` that `who` still carries in their hands, the first
/// of them if none is, to be put away. False when none is left.
pub(super) fn take_off(world: &mut World, who: Entity, taken: &[u64]) -> bool {
    let left: Vec<Entity> = taken
        .iter()
        .filter_map(|&id| Some(carried::find_by_id(world, who, id)?.item))
        .collect();
    let Some(&first) = left.first() else {
        return false;
    };
    let in_hand = |item: &Entity| {
        carried::find(world, who, *item)
            .is_some_and(|c| matches!(c.at, Location::Worn(slot) if slot.is_hand()))
    };
    if !left.iter().any(in_hand) && rules::take_out(world, who, first).is_err() {
        let _ = rules::drop_item(world, who, first, u16::MAX);
    }
    true
}
