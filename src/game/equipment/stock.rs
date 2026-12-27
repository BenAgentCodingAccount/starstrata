//! Items by kind, for building costs and refunds: take a count of a kind
//! from everything carried, in carried order, and give new items to a
//! character (into hands and quick-store, the rest at their feet).

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::carried::{carried, count_kind, find};
use super::moves::{despawn_tree, drop_dependents, lift, Source};
use super::rules::{pick_up, pick_up_in_hand};
use super::{Location, Refusal};
use crate::game::crafting::{VariantId, Ware};
use crate::game::defs::Defs;
use crate::game::fabricator::Pick;
use crate::game::spawn_with_id;
use crate::game::world::{Item, PersistId, Position};

/// Whether `who` carries at least `count` of each `(kind, count)` in
/// `cost`.
pub fn affords(world: &World, who: Entity, cost: &[(u16, u16)]) -> bool {
    cost.iter()
        .all(|&(kind, count)| count_kind(world, who, kind) >= u32::from(count))
}

/// Remove `count` items of `kind` from what `who` carries, stack by stack
/// in carried order; an emptied stack is despawned. All or nothing:
/// [`Refusal::NotEnough`] when they carry fewer.
pub fn take_kind(world: &mut World, who: Entity, kind: u16, count: u16) -> Result<(), Refusal> {
    match count {
        0 => Ok(()),
        _ => take_pick(world, who, Pick::Any(kind), count).map(|_| ()),
    }
}

/// How many of what `pick` takes `who` carries.
pub fn count_pick(world: &World, who: Entity, pick: Pick) -> u32 {
    let all = carried(world, who).into_iter();
    let stacks = all.filter_map(|c| world.get::<Item>(c.item));
    let fits = stacks.filter(|item| pick.takes(Ware::of(item)));
    fits.map(|item| u32::from(item.stack_count)).sum()
}

/// Remove `count` of what `pick` takes from what `who` carries, as
/// [`take_kind`] does. Returns the first of what was taken.
pub fn take_pick(world: &mut World, who: Entity, pick: Pick, count: u16) -> Result<Ware, Refusal> {
    if count_pick(world, who, pick) < u32::from(count) {
        return Err(Refusal::NotEnough);
    }
    let (mut left, mut first) = (count, None);
    for listed in carried(world, who) {
        if left == 0 {
            break;
        }
        // Re-found each time: a dropped dependent is no longer carried.
        let Some(c) = find(world, who, listed.item) else {
            continue;
        };
        let Some(&it) = world.get::<Item>(c.item) else {
            continue;
        };
        if !pick.takes(Ware::of(&it)) {
            continue;
        }
        first.get_or_insert(Ware::of(&it));
        let take = left.min(it.stack_count);
        left -= take;
        let part = lift(world, who, c.item, Source::Carried(c.at), take);
        despawn_tree(world, part);
        if let (Location::Worn(slot), Some(feet)) = (c.at, world.get::<Position>(who).copied()) {
            if take == it.stack_count {
                drop_dependents(world, who, slot, feet);
            }
        }
    }
    first.ok_or(Refusal::NotEnough)
}

/// Use up one of the stack `item` that `who` carries (a pill swallowed, a
/// medipen spent); an emptied stack is despawned. [`Refusal::NoSuchItem`]
/// when they don't carry it.
pub fn use_one(world: &mut World, who: Entity, item: Entity) -> Result<(), Refusal> {
    let c = find(world, who, item).ok_or(Refusal::NoSuchItem)?;
    let whole = world
        .get::<Item>(item)
        .is_some_and(|it| it.stack_count <= 1);
    let part = lift(world, who, item, Source::Carried(c.at), 1);
    despawn_tree(world, part);
    if let (true, Location::Worn(slot), Some(feet)) =
        (whole, c.at, world.get::<Position>(who).copied())
    {
        drop_dependents(world, who, slot, feet);
    }
    Ok(())
}

/// Give `who` `count` new items of `kind`, in stacks of at most the kind's
/// `max_stack`: each goes on the ground at `at` and is picked up into the
/// hands or worn storage; what does not fit, or would carry them past the
/// hard mass limit, stays there.
pub fn give(world: &mut World, who: Entity, at: Position, kind: u16, count: u16) {
    give_made(world, who, at, (kind, None), count);
}

/// [`give`], of `count` of `kind` that are `variant`.
pub fn give_made(
    world: &mut World,
    who: Entity,
    at: Position,
    (kind, variant): (u16, Option<VariantId>),
    count: u16,
) {
    for entity in put_down_made(
        world,
        at,
        Ware {
            item: kind,
            variant,
        },
        count,
    ) {
        let _ = pick_up(world, who, entity, u16::MAX);
    }
}

/// Give `who` `count` new of `ware`, into their hands only: what they
/// can't hold stays on the ground at `at`. For crew nobody plays, who put
/// away what is in their hands but never look in their bags for it
/// ([`crate::game::jobs`]).
pub fn hand(world: &mut World, who: Entity, at: Position, ware: impl Into<Ware>, count: u16) {
    for entity in put_down_made(world, at, ware.into(), count) {
        let _ = pick_up_in_hand(world, who, entity, u16::MAX);
    }
}

/// Put `count` new items of `kind` on the ground at `at`, onto the stacks of
/// it lying there first (lowest `PersistId` first; none claimed for a job, left alone,
/// burning or scorched), then in new ones.
pub fn pile_up(world: &mut World, at: Position, kind: u16, count: u16) {
    pile_up_made(world, at, (kind, None), count);
}

/// [`pile_up`] of `count` of `kind` that are `variant`: only onto stacks of
/// the same.
pub fn pile_up_made(
    world: &mut World,
    at: Position,
    (kind, variant): (u16, Option<VariantId>),
    count: u16,
) {
    let mut stacks: Vec<(u64, Entity)> = crate::game::read::with::<Item>(world)
        .filter(|(e, item)| {
            (item.item_type_id, item.variant) == (kind, variant)
                && e.get::<Position>() == Some(&at)
                && !e.contains::<crate::game::reservations::ReservedFor>()
                && !e.contains::<crate::game::left_alone::LeftAlone>()
                && !e.contains::<crate::game::fire::Burning>()
                && !e.contains::<crate::game::fire::ItemCondition>()
        })
        .filter_map(|(e, _)| Some((e.get::<PersistId>()?.0, e.id())))
        .collect();
    stacks.sort_unstable();
    let mut left = count;
    for (_, stack) in stacks {
        if let Some(mut item) = world.get_mut::<Item>(stack) {
            let more = left.min(item.space_remaining());
            item.stack_count += more;
            left -= more;
        }
    }
    put_down_made(
        world,
        at,
        Ware {
            item: kind,
            variant,
        },
        left,
    );
}

/// [`put_down`] of just `ware`.
pub fn put_down_made(world: &mut World, at: Position, ware: Ware, count: u16) -> Vec<Entity> {
    let made = put_down(world, at, ware.item, count);
    for &stack in &made {
        if let Some(mut item) = world.get_mut::<Item>(stack) {
            item.variant = ware.variant;
        }
    }
    made
}

/// Make `count` new items of `kind` on the ground at `at`, in stacks of at
/// most the kind's `max_stack`. Returns the stacks, in the order made.
pub fn put_down(world: &mut World, at: Position, kind: u16, count: u16) -> Vec<Entity> {
    let mut left = count;
    let mut made = Vec::new();
    while left > 0 {
        let item = world.resource::<Defs>().new_item(kind, left);
        left -= item.stack_count.max(1).min(left);
        made.push(spawn_with_id(world, (at, item)));
    }
    made
}
