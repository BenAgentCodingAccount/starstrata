//! A tick of someone's first order: walk to where it is done from, then give
//! the commands that do it, then wait until it is done.
//!
//! An order that can't be done (no way there, no materials, nothing to
//! mend) is dropped, and the next one begins.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::{item_use, GraceWait, OrderQueue, PawnOrder, GRACE_TICKS};
use crate::game::blueprint::blocks;
use crate::game::blueprint::{affords, needs_at};
use crate::game::breach;
use crate::game::construction::{ConstructionSite, SiteAction};
use crate::game::defs::Defs;
use crate::game::equipment::{carried, outside, rules, ItemPlace, Location, StorageUnit};
use crate::game::fabricator;
use crate::game::front::Access;
use crate::game::grid::Grids;
use crate::game::heading::Heading;
use crate::game::jobs::outside::way_in::gets_in;
use crate::game::looting::{self, Looting};
use crate::game::medical::hazard::safe_unsuited;
use crate::game::medical::{Lying, Treating};
use crate::game::objects::build::{site_over, tiles_of};
use crate::game::orders::give_next_tick;
use crate::game::pathfinding::{crew_can_stand, find_path_out};
use crate::game::read;
use crate::game::refining;
use crate::game::remains::errand;
use crate::game::repair::Repair;
use crate::game::spacewalk;
use crate::game::spots;
use crate::game::storage;
use crate::game::systems::person_at;
use crate::game::world::{Item, Path, PersistId, Piloting, PlayerCommand, Position, WorkingOn};

/// A tile to do something from, and the way to face there if it matters.
type Stand = (Position, Option<Heading>);

/// Carry on with what `who` was left doing ([`finishes_step`]), else with
/// their orders, or the wait after either. Returns whether they had any of
/// these, so their routine stays out of it. Called for people who
/// are not down and not possessed.
pub(crate) fn carry_out(world: &mut World, grids: &Grids, who: Entity) -> bool {
    let acted = world.get::<OrderQueue>(who).is_some_and(|q| q.acted);
    if !acted && finishes_step(world, who) {
        return true;
    }
    let Some(queue) = world.get::<OrderQueue>(who) else {
        return wait_out_grace(world, who);
    };
    let Some(&order) = queue.orders.front() else {
        next_order(world, who);
        return true;
    };
    run(world, grids, who, order, acted, Holder::Orders);
    true
}

/// Whose `order` is carried out: their orders' first, or their job's step
/// ([`crate::game::jobs`]). Says what to do once it is over or can't be
/// done, and where to note that its commands were given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Holder {
    Orders,
    Job,
}

/// A tick of carrying out `order` (its commands already given when
/// `acted`): walk to where it is done from, give its commands there, then
/// wait for them; tell the holder once it is over or can't be done.
pub(crate) fn run(
    world: &mut World,
    grids: &Grids,
    who: Entity,
    order: PawnOrder,
    acted: bool,
    holder: Holder,
) {
    let Some(&here) = world.get::<Position>(who) else {
        done(world, who, holder);
        return;
    };
    match order {
        PawnOrder::Attack { who: foe, .. } => {
            if !super::attack::pursue(world, grids, who, foe) {
                done(world, who, holder);
            }
            return;
        }
        PawnOrder::Body { body, deed, .. } => {
            match errand::step(world, grids, who, body, deed) {
                errand::Went::On => return,
                errand::Went::Done => {}
                // It waits for whoever can.
                errand::Went::No => errand::leave(world, body, deed),
            }
            done(world, who, holder);
            return;
        }
        PawnOrder::Breach { at } => {
            if !breach::order::step(world, grids, who, at) {
                done(world, who, holder);
            }
            return;
        }
        // There they stay.
        PawnOrder::Hold(to) if here == to || beside_taken(world, who, here, to) => {
            if let Some(mut path) = world.get_mut::<Path>(who) {
                path.0.clear();
            }
            return;
        }
        // At the helm they stay, until the controls are handed back.
        PawnOrder::Fly(at) if crate::game::controls::is_at(world, who, at) => {
            if let Some(mut path) = world.get_mut::<Path>(who) {
                path.0.clear();
            }
            return;
        }
        _ => {}
    }
    // Pushed off the helm they go back to it.
    if acted && !matches!(order, PawnOrder::Fly(_)) {
        // Only work on a site, a refinery or a fabricator, and looting, take more than the tick they were commanded in.
        let works = world.get::<WorkingOn>(who) == Some(&WorkingOn(order.at()));
        let uses = matches!(order, PawnOrder::Use { .. }) && world.get::<Treating>(who).is_some();
        if !works && !uses && world.get::<Looting>(who).is_none() {
            done(world, who, holder);
            go_back_for_more(world, who, order);
        }
        return;
    }
    // Someone stands where they were sent: beside them is close enough.
    if matches!(order, PawnOrder::Move(to) if beside_taken(world, who, here, to)) {
        done(world, who, holder);
        return;
    }
    if world.get::<Lying>(who).is_some() {
        give_next_tick(world, who, [PlayerCommand::Rest { down: false }]);
    }
    let stands = stands(world, grids, &order);
    if on_the_way(world, grids, who, here, &stands) {
        return;
    }
    let out = spacewalk::is_suited(world, who);
    let stands = free_stands(world, grids, who, here, stands, out);
    let stands = kept_out(world, grids, order, stands, out);
    if let Some(&(_, face)) = stands.iter().find(|(at, _)| *at == here) {
        act(world, grids, who, order, face, holder);
    } else if !is_walking_to(world, who, &stands) {
        set_out(world, grids, who, here, order, &stands, holder, out);
    }
}

/// Whether `who` stands where `order` is done from.
pub(crate) fn at_stand(world: &World, grids: &Grids, who: Entity, order: &PawnOrder) -> bool {
    let here = world.get::<Position>(who);
    stands(world, grids, order)
        .iter()
        .any(|(at, _)| Some(at) == here)
}

/// The holder's order is over, or can't be done.
fn done(world: &mut World, who: Entity, holder: Holder) {
    match holder {
        Holder::Orders => next_order(world, who),
        Holder::Job => crate::game::jobs::step_done(world, who),
    }
}

/// Once `order` has brought some of a stack too heavy for one go, `who`
/// fetches and brings more of it next.
fn go_back_for_more(world: &mut World, who: Entity, order: PawnOrder) {
    let PawnOrder::Bring { item, from, .. } = order else {
        return;
    };
    let left = crate::game::persist_index::by_id(world, item);
    if left.and_then(|e| outside::place_of(world, e)) != Some(from) {
        return;
    }
    let mut person = world.entity_mut(who);
    let mut queue = person.take::<OrderQueue>().unwrap_or_default();
    queue.orders.push_front(order);
    queue.orders.push_front(PawnOrder::PickUp { item, from });
    person.remove::<GraceWait>().insert(queue);
}

/// The stack of `kind` that `who` got when they fetched `item`: itself, else
/// one it went onto, in the hands first.
fn fetched(world: &World, who: Entity, item: u64, kind: u16) -> Option<Entity> {
    if let Some(it) = carried::find_by_id(world, who, item) {
        return Some(it.item);
    }
    let mut same = carried::carried(world, who);
    same.retain(|c| {
        world
            .get::<Item>(c.item)
            .is_some_and(|i| i.item_type_id == kind)
    });
    let in_hand = |c: &&carried::Carried| matches!(c.at, Location::Worn(s) if s.is_hand());
    same.iter().find(in_hand).or(same.first()).map(|c| c.item)
}

/// Put `count` of what they fetched ([`fetched`]) into the storage unit at
/// `at`, or down there from beside it. `None` when they don't have it, or it
/// doesn't fit.
fn bring_command(
    world: &World,
    grids: &Grids,
    who: Entity,
    (item, kind, count): (u64, u16, u16),
    at: Position,
) -> Option<PlayerCommand> {
    let stack = fetched(world, who, item, kind)?;
    let item = world.get::<PersistId>(stack)?.0;
    if let Some(unit) = storage::unit_at(world, at) {
        let to = ItemPlace::Container(world.get::<PersistId>(unit)?.0);
        let fits = rules::fits_in(world, who, stack, unit);
        return fits.then_some(PlayerCommand::MoveItem { item, count, to });
    }
    let here = world.get::<Position>(who)?;
    let way = |to: u16, from: u16| (i32::from(to) - i32::from(from)).clamp(-1, 1) as i8;
    spots::takes_things(world.resource(), grids, at).then(|| PlayerCommand::Place {
        item,
        count,
        dx: way(at.x, here.x),
        dy: way(at.y, here.y),
        spot: spots::free_spot(world, at),
    })
}

/// The holder's order has had its commands given.
fn mark_acted(world: &mut World, who: Entity, holder: Holder) {
    match holder {
        Holder::Orders => {
            if let Some(mut queue) = world.get_mut::<OrderQueue>(who) {
                queue.acted = true;
            }
        }
        Holder::Job => crate::game::jobs::mark_acted(world, who),
    }
}

/// Whether `who` is at something no order of theirs began: the site, the
/// treatment or the looting they were on when the player let go of them. They stay and
/// finish that one thing, and without orders wait a moment after it.
fn finishes_step(world: &mut World, who: Entity) -> bool {
    if let Some(&WorkingOn(site)) = world.get::<WorkingOn>(who) {
        let (at, heading) = (world.get::<Position>(who), world.get::<Heading>(who));
        let faced = at.zip(heading).and_then(|(at, &heading)| {
            let (x, y) = at.faced(heading)?;
            Some(at.with_xy(x, y))
        });
        if !faced.is_some_and(|f| crate::game::objects::build::faces(world, f, site)) {
            // No work gets done from here: don't wait for it.
            world.entity_mut(who).remove::<WorkingOn>();
        }
    }
    let mut person = world.entity_mut(who);
    let at_it = person.contains::<WorkingOn>()
        || person.contains::<Treating>()
        || person.contains::<Looting>();
    if at_it && !person.contains::<OrderQueue>() {
        person.insert(GraceWait(GRACE_TICKS));
    }
    at_it
}

/// A tick of the wait after the last order; whether there was one.
fn wait_out_grace(world: &mut World, who: Entity) -> bool {
    let Some(mut grace) = world.get_mut::<GraceWait>(who) else {
        return false;
    };
    grace.0 = grace.0.saturating_sub(1);
    if grace.0 == 0 {
        world.entity_mut(who).remove::<GraceWait>();
    }
    true
}

/// The first order is over: on to the next, or the wait after the last.
fn next_order(world: &mut World, who: Entity) {
    if let Some(mut queue) = world.get_mut::<OrderQueue>(who) {
        queue.acted = false;
        queue.orders.pop_front();
        if !queue.orders.is_empty() {
            return;
        }
    }
    let mut person = world.entity_mut(who);
    person.remove::<OrderQueue>().insert(GraceWait(GRACE_TICKS));
    if let Some(mut path) = person.get_mut::<Path>() {
        path.0.clear();
    }
}

/// Whether the path `who` is on ends at one of `stands`.
fn is_walking_to(world: &World, who: Entity, stands: &[Stand]) -> bool {
    let end = world.get::<Path>(who).and_then(|p| p.0.last());
    end.is_some_and(|end| stands.iter().any(|(at, _)| at == end))
}

#[allow(clippy::too_many_arguments)]
/// Start walking from `here` to the nearest of `stands`, or drop the order.
fn set_out(
    world: &mut World,
    grids: &Grids,
    who: Entity,
    here: Position,
    order: PawnOrder,
    stands: &[Stand],
    holder: Holder,
    out: bool,
) {
    let route = commands_for(world, grids, who, order).and_then(|_| {
        let goals = stands.iter().map(|&(at, _)| at);
        shortest_path(world.resource::<Defs>(), grids, here, goals, out)
    });
    let Some(route) = route else {
        done(world, who, holder);
        return;
    };
    // Walking off stops work and leaves a helm, as a move does.
    world
        .entity_mut(who)
        .remove::<(WorkingOn, Piloting)>()
        .insert(Path(route));
}

/// `who` stands where the order is done from: do it.
fn act(
    world: &mut World,
    grids: &Grids,
    who: Entity,
    order: PawnOrder,
    face: Option<Heading>,
    holder: Holder,
) {
    if let Some(mut path) = world.get_mut::<Path>(who) {
        path.0.clear();
    }
    let Some(command) = commands_for(world, grids, who, order) else {
        done(world, who, holder);
        return;
    };
    let Some(command) = command else {
        done(world, who, holder); // being there is all of it
        return;
    };
    // A site can't be placed under someone: wait for them to walk on.
    if matches!(command, PlayerCommand::PlaceSite { .. }) && person_at(world, order.at()) {
        return;
    }
    let commands = match order {
        PawnOrder::Use { item, kind, .. } => fetched(world, who, item, kind)
            .and_then(|item| item_use::commands(world, who, item))
            .unwrap_or_default(),
        _ => vec![command],
    };
    let turn = face
        .filter(|&h| world.get::<Heading>(who) != Some(&h))
        .map(|h| PlayerCommand::Face {
            dx: h.dx(),
            dy: h.dy(),
        });
    // `spot_system` runs later this tick, before the turn: turn first, and
    // put it down once they face there.
    if let (Some(turn), PlayerCommand::Place { .. }) = (turn, command) {
        give_next_tick(world, who, [turn]);
        return;
    }
    give_next_tick(world, who, turn.into_iter().chain(commands));
    mark_acted(world, who, holder);
}

/// Whether `who` has what `order` takes right now: the materials, the item,
/// room for it. Not whether they can get there.
pub fn can_do(world: &World, who: Entity, order: PawnOrder) -> bool {
    commands_for(world, world.resource::<Grids>(), who, order).is_some()
}

/// The command that does `order` once `who` is there: `Some(None)` when
/// being there is enough, `None` when it can't be done as things are.
fn commands_for(
    world: &World,
    grids: &Grids,
    who: Entity,
    order: PawnOrder,
) -> Option<Option<PlayerCommand>> {
    let command = match order {
        PawnOrder::Move(_) | PawnOrder::Hold(_) => return Some(None),
        PawnOrder::Attack { who: foe, .. } => {
            return super::attack::can_attack(world, who, foe).then_some(None)
        }
        PawnOrder::Body { body, deed, .. } => {
            return errand::can(world, grids, who, body, deed).then_some(None)
        }
        PawnOrder::Breach { at } => {
            return breach::order::can(world, grids, who, at).then_some(None)
        }
        PawnOrder::PickUp { item, from } => pick_up_command(world, who, item, from)?,
        PawnOrder::Drop { item, at } => put_down_command(world, who, item, at)?,
        PawnOrder::Bring {
            item,
            kind,
            count,
            at,
            ..
        } => bring_command(world, grids, who, (item, kind, count), at)?,
        PawnOrder::Use { item, kind, .. } => {
            let item = fetched(world, who, item, kind)?;
            let mut commands = item_use::commands(world, who, item)?;
            commands.pop()?
        }
        PawnOrder::Build { action, at } => site_command(world, grids, who, action, at)?,
        PawnOrder::Deconstruct(at) => site_command(world, grids, who, SiteAction::Deconstruct, at)?,
        PawnOrder::CancelSite(at) => read::with::<ConstructionSite>(world)
            .any(|(e, _)| e.get::<Position>() == Some(&at))
            .then_some(PlayerCommand::CancelSite)?,
        PawnOrder::Repair(at) => {
            let map = &grids.get(at.grid)?.level(at.z)?.tile_map;
            let of_tile = || Repair::needed_at(world.resource::<Defs>(), map, at.x, at.y);
            let repair = crate::game::power::fault::repair_at(world, at)
                .or_else(|| of_tile().map(SiteAction::Repair))?;
            site_command(world, grids, who, repair, at)?
        }
        PawnOrder::Refuel { item, at } => refuel_command(world, who, item, at)?,
        PawnOrder::Refine { item, at } => refine_command(world, grids, who, item, at)?,
        PawnOrder::Fabricate { item, at } => fabricate_command(world, grids, who, item, at)?,
        PawnOrder::Stock { item, at } => {
            let stack = carried::find_by_id(world, who, item)?.item;
            let kind = world.get::<Item>(stack)?.item_type_id;
            let room = crate::game::stocking::takes(world.resource(), grids, at, kind);
            (room > 0).then_some(PlayerCommand::Stock { item })?
        }
        PawnOrder::ManSensors(at) => {
            crate::game::sensors::is_ready(grids, at).then_some(PlayerCommand::ManSensors)?
        }
        PawnOrder::Fly(at) => {
            crate::game::controls::is_helm(grids, at).then_some(PlayerCommand::Interact)?
        }
        PawnOrder::Farm(at) => {
            let chore = crate::game::farming::chore_at(world.resource(), grids, at);
            chore.map(|_| PlayerCommand::Farm)?
        }
        PawnOrder::Loot {
            who: from,
            item,
            at,
        } => {
            let fallen = crate::game::persist_index::by_id(world, from)
                .filter(|&f| world.get::<Position>(f) == Some(&at))
                .filter(|&f| looting::may_loot(world, who, f))?;
            looting::has(world, fallen, item).then_some(PlayerCommand::Loot { from, item })?
        }
    };
    Some(Some(command))
}

/// Take `item`, loose at `from` or inside a container there. `None` when it
/// is gone or they have no room for it.
fn pick_up_command(world: &World, who: Entity, item: u64, from: Position) -> Option<PlayerCommand> {
    let count = u16::MAX;
    let is_it = |e: Entity| world.get::<PersistId>(e).is_some_and(|id| id.0 == item);
    let lies_there =
        |&e: &Entity| world.get::<Item>(e).is_some() && world.get::<Position>(e) == Some(&from);
    let loose = crate::game::persist_index::by_id(world, item).filter(lies_there);
    if let Some(loose) = loose {
        rules::pickup_place(world, who, loose)?;
        return Some(PlayerCommand::PickUp { item, count });
    }
    let stored = outside::containers_at(world, from)
        .into_iter()
        .flat_map(|c| outside::inside(world, c))
        .find(|c| is_it(c.item))?;
    let to = rules::pickup_place(world, who, stored.item)?;
    Some(PlayerCommand::MoveItem { item, count, to })
}

/// Load the fuelled object at `at` with the carried `item`. `None` when
/// they don't carry it or it takes none of it.
fn refuel_command(world: &World, who: Entity, item: u64, at: Position) -> Option<PlayerCommand> {
    let stack = carried::find_by_id(world, who, item)?.item;
    let object = crate::game::objects::object_at(world, at)?.entity;
    (crate::game::power::fuel::takes(world, object, stack) > 0)
        .then_some(PlayerCommand::Refuel { item })
}

/// Load the refinery at `at` with the carried `item` and work at it. `None`
/// when it does not run, or has no ore in it and takes none of that.
fn refine_command(
    world: &World,
    grids: &Grids,
    who: Entity,
    item: Option<u64>,
    at: Position,
) -> Option<PlayerCommand> {
    let stack = item.and_then(|id| carried::find_by_id(world, who, id));
    let loads = stack.is_some_and(|c| refining::takes(world, grids, at, c.item) > 0);
    (loads || refining::is_ready(grids, at)).then_some(PlayerCommand::Refine { item })
}

/// Put the carried `item` into the fabricator at `at` and work at it. `None`
/// when it lacks none of that, and is not ready for them to work at.
fn fabricate_command(
    world: &World,
    grids: &Grids,
    who: Entity,
    item: Option<u64>,
    at: Position,
) -> Option<PlayerCommand> {
    let stack = item.and_then(|id| carried::find_by_id(world, who, id));
    let loads = stack.is_some_and(|c| fabricator::takes(world, grids, at, c.item) > 0);
    let works = || {
        fabricator::is_ready(grids, world.resource::<Defs>(), at)
            && fabricator::is_able(world, grids, who, at)
    };
    (loads || works()).then_some(PlayerCommand::Fabricate { item })
}

/// Put the carried `item` into the storage unit at `at`, or down there
/// without one. `None` when they don't have it or it does not fit.
fn put_down_command(world: &World, who: Entity, item: u64, at: Position) -> Option<PlayerCommand> {
    let count = u16::MAX;
    let carried = carried::find_by_id(world, who, item)?.item;
    let Some(unit) = storage::unit_at(world, at) else {
        return Some(PlayerCommand::Drop { item, count });
    };
    let to = ItemPlace::Container(world.get::<PersistId>(unit)?.0);
    rules::fits_in(world, who, carried, unit).then_some(PlayerCommand::MoveItem { item, count, to })
}

/// Place a site for `action` at `at`, or work on the one that is there.
/// `None` when they lack the materials, a site for something else is
/// there, or the object there already has a site on another of its tiles.
fn site_command(
    world: &World,
    grids: &Grids,
    who: Entity,
    action: SiteAction,
    at: Position,
) -> Option<PlayerCommand> {
    let site = read::with::<ConstructionSite>(world)
        .find(|(e, _)| e.get::<Position>() == Some(&at))
        .map(|(_, site)| site.action);
    let tiles = crate::game::objects::site_tiles(world, at);
    let elsewhere = || {
        read::with::<ConstructionSite>(world).any(|(e, _)| {
            e.get::<Position>()
                .is_some_and(|p| *p != at && tiles.contains(p))
        })
    };
    match site {
        Some(there) if there == action => Some(PlayerCommand::Interact),
        Some(_) => None,
        None if elsewhere() => None,
        None => affords(world, who, &needs_at(world, grids, at, action))
            .then_some(PlayerCommand::PlaceSite { action }),
    }
}

/// Whether `here` is within two steps of `to`, where someone else stays.
fn beside_taken(world: &World, who: Entity, here: Position, to: Position) -> bool {
    let away = here.x.abs_diff(to.x) + here.y.abs_diff(to.y);
    (here.grid, here.z) == (to.grid, to.z)
        && (1..=2).contains(&away)
        && crate::game::spacing::is_taken(world, who, to)
}

/// Whether `who` is still walking to one of `stands` that is as good as when
/// they set out: nothing to do but walk on. Asked first, as it is so on
/// nearly every tick, and it looks at that one place alone.
fn on_the_way(world: &World, grids: &Grids, who: Entity, here: Position, stands: &[Stand]) -> bool {
    let end = world.get::<Path>(who).and_then(|p| p.0.last());
    let to = stands.iter().map(|s| s.0).find(|at| Some(at) == end);
    to.is_some_and(|to| {
        !stands.iter().any(|&(at, _)| at == here)
            && (can_stand(world.resource::<Defs>(), grids, to)
                || spacewalk::can_stay(grids, world.resource(), to))
            && !crate::game::spacing::is_taken(world, who, to)
    })
}

/// Those of `stands` nobody else stays on ([`crate::game::spacing`]), or
/// all of them when each is taken. Where `who` stands already is theirs;
/// so is a place to do something right there, which takes but a moment.
fn free_stands(
    world: &World,
    grids: &Grids,
    who: Entity,
    here: Position,
    stands: Vec<Stand>,
    out: bool,
) -> Vec<Stand> {
    // The only place is the place, taken or not: no need to look for others.
    if stands.len() <= 1 {
        return stands;
    }
    let defs = world.resource::<Defs>();
    let free = |at: Position| at == here || !crate::game::spacing::is_taken(world, who, at);
    let some: Vec<Stand> = stands
        .iter()
        .copied()
        .filter(|&(at, _)| {
            let stays = out && spacewalk::can_stay(grids, defs, at);
            free(at) && (can_stand(defs, grids, at) || stays)
        })
        .collect();
    if some.is_empty() {
        stands
    } else {
        some
    }
}

/// Of `stands`, those out in space for someone suited (`out`) who builds
/// something nobody can walk through, where there is any and no other has air:
/// so nobody walls themselves in. Where that is their only way in, those they
/// get back from.
fn kept_out(
    world: &World,
    grids: &Grids,
    order: PawnOrder,
    stands: Vec<Stand>,
    out: bool,
) -> Vec<Stand> {
    let defs = world.resource::<Defs>();
    let walls = matches!(order, PawnOrder::Build { action, .. } if blocks(defs, action));
    if !out || !walls {
        return stands;
    }
    let safe = |at: Position| can_stand(defs, grids, at) && safe_unsuited(defs, grids, at);
    if stands.iter().any(|&(at, _)| safe(at)) {
        return stands;
    }
    let back = |&(at, _): &Stand| {
        let stays = can_stand(defs, grids, at) || spacewalk::can_stay(grids, defs, at);
        stays && gets_in(defs, grids, at, Some(order.at()))
    };
    let some: Vec<Stand> = stands.iter().copied().filter(back).collect();
    let outside = |&(at, _): &Stand| spacewalk::can_stay(grids, defs, at);
    let best: Vec<Stand> = some.iter().copied().filter(outside).collect();
    let choices = [best, some, stands];
    let found = choices.into_iter().find(|c| !c.is_empty());
    found.unwrap_or_default()
}

/// Where the storage unit that `order` takes from or puts into is used
/// from; `None` when it uses none.
fn unit_stands(world: &World, grids: &Grids, order: &PawnOrder) -> Option<Vec<Stand>> {
    let at = order.at();
    let unit = storage::unit_at(world, at)?;
    let is_it = |e: Entity, item: u64| world.get::<PersistId>(e).is_some_and(|id| id.0 == item);
    let uses_it = match *order {
        PawnOrder::PickUp { item, .. } => outside::inside(world, unit)
            .iter()
            .any(|c| is_it(c.item, item)),
        PawnOrder::Drop { .. } | PawnOrder::Bring { .. } => true,
        _ => false,
    };
    if !uses_it {
        return None;
    }
    let access = world.get::<StorageUnit>(unit)?.access;
    let level = grids.get(at.grid)?.level(at.z)?;
    let stands = access.stands(world.resource::<Defs>(), level, at.xy());
    let stand = |((x, y), side): ((u16, u16), Heading)| (at.with_xy(x, y), Some(side.opposite()));
    Some(stands.into_iter().map(stand).collect())
}

/// Where `order` can be done from.
pub(crate) fn stands(world: &World, grids: &Grids, order: &PawnOrder) -> Vec<Stand> {
    let at = order.at();
    if let Some(stands) = unit_stands(world, grids, order) {
        return stands;
    }
    let on_it = can_stand(world.resource::<Defs>(), grids, at);
    match *order {
        PawnOrder::Move(_) | PawnOrder::Hold(_) => vec![(at, None)],
        PawnOrder::PickUp { .. } | PawnOrder::Use { .. } if on_it => vec![(at, None)],
        // Into a storage unit from beside it; on the floor only right there.
        PawnOrder::Drop { .. } if on_it || storage::unit_at(world, at).is_none() => {
            vec![(at, None)]
        }
        // Beside any tile of the object, facing it.
        PawnOrder::Refuel { .. } => {
            let tiles = crate::game::objects::site_tiles(world, at);
            tiles
                .iter()
                .flat_map(|&t| beside(t))
                .filter(|(p, _)| !tiles.contains(p))
                .collect()
        }
        PawnOrder::Refine { .. }
        | PawnOrder::Fabricate { .. }
        | PawnOrder::Stock { .. }
        | PawnOrder::Farm(_)
        | PawnOrder::ManSensors(_)
        | PawnOrder::Fly(_) => {
            let defs = world.resource::<Defs>();
            let level = grids.get(at.grid).and_then(|g| g.level(at.z));
            let access = level.and_then(|l| Access::at(defs, &l.tile_map, at.x, at.y));
            let stands = level.zip(access).map(|(l, a)| a.stands(defs, l, at.xy()));
            let stands = stands.into_iter().flatten();
            stands
                .map(|((x, y), side)| (at.with_xy(x, y), Some(side.opposite())))
                .collect()
        }
        // An object is begun from beside its anchor, then built from beside
        // any of its tiles, never from on them.
        PawnOrder::Build {
            action: action @ SiteAction::BuildObject(_),
            ..
        } => {
            let tiles = tiles_of(world.resource::<Defs>(), action, at);
            let begun = site_over(world, at).is_some();
            let from = if begun { &tiles[..] } else { &tiles[..1] };
            from.iter()
                .flat_map(|&t| beside(t))
                .filter(|(p, _)| !tiles.contains(p))
                .collect()
        }
        // A fixture is on one side of its wall.
        PawnOrder::Build {
            action: SiteAction::Mount { side, .. } | SiteAction::Unmount { side },
            ..
        } => beside(at)
            .filter(|s| s.1 == Some(side.opposite()))
            .collect(),
        _ => beside(at).collect(),
    }
}

/// The tiles next to `at`, each with the way to face it.
pub(crate) fn beside(at: Position) -> impl Iterator<Item = Stand> {
    Heading::ALL.into_iter().filter_map(move |h| {
        let (x, y) = at.faced(h)?;
        Some((at.with_xy(x, y), Some(h.opposite())))
    })
}

pub(crate) fn can_stand(defs: &Defs, grids: &Grids, at: Position) -> bool {
    grids
        .get(at.grid)
        .and_then(|g| g.level(at.z))
        .is_some_and(|level| crew_can_stand(defs, level, at.x, at.y))
}

/// The shortest way from `from` to any of `goals`, the first of equals. It
/// may go `out` into space for someone dressed for it
/// ([`crate::game::spacewalk::is_suited`]).
pub(crate) fn shortest_path(
    defs: &Defs,
    grids: &Grids,
    from: Position,
    goals: impl Iterator<Item = Position>,
    out: bool,
) -> Option<Vec<Position>> {
    // The nearest in a straight line first, up to the first that can't be
    // closer than the best so far: most need no search.
    let mut goals: Vec<(usize, usize, Position)> = goals
        .enumerate()
        .filter_map(|(i, goal)| Some((straight(grids, from, goal)?, i, goal)))
        .collect();
    goals.sort_unstable_by_key(|&(least, i, _)| (least, i));
    let mut best: Option<(usize, usize, Vec<Position>)> = None;
    for (least, i, goal) in goals {
        if best.as_ref().is_some_and(|b| (least, i) > (b.0, b.1)) {
            break;
        }
        if let Some(path) = find_path_out(grids, defs, from, goal, out) {
            if best.as_ref().is_none_or(|b| (path.len(), i) < (b.0, b.1)) {
                best = Some((path.len(), i, path));
            }
        }
    }
    best.map(|(.., path)| path)
}

/// How many tiles `to` is from `from` as the crow flies, along the tiles;
/// no way there has fewer steps. `None` when no docks join their grids.
fn straight(grids: &Grids, from: Position, to: Position) -> Option<usize> {
    let docks = &grids.docks;
    if docks.root(from.grid) != docks.root(to.grid) {
        return None;
    }
    let tile = |p: Position| docks.to_root_tile(p.grid, i32::from(p.x), i32::from(p.y));
    let ((x, y), (to_x, to_y)) = (tile(from), tile(to));
    Some((x.abs_diff(to_x) + y.abs_diff(to_y)) as usize)
}

/// How many steps `from` is from `at`, or from beside it when nobody can
/// stand there. `None` when there is no way.
pub(crate) fn steps_to(
    defs: &Defs,
    grids: &Grids,
    from: Position,
    at: Position,
    out: bool,
) -> Option<usize> {
    path_to(defs, grids, from, at, out).map(|p| p.len())
}

/// No fewer steps than these lead from `from` to `at` ([`steps_to`]),
/// whatever is in the way: a step, up stairs or through a dock too, goes one
/// tile at most. `None` when no docks join their grids, so nobody can walk.
pub(crate) fn least_steps(
    defs: &Defs,
    grids: &Grids,
    from: Position,
    at: Position,
) -> Option<usize> {
    let straight = straight(grids, from, at)?;
    // Beside it will do where nobody can stand on it.
    let beside = usize::from(!can_stand(defs, grids, at));
    Some(straight.saturating_sub(beside))
}

/// The way from `from` to `at`, or to beside it when nobody can stand
/// there. `None` when there is none.
pub(crate) fn path_to(
    defs: &Defs,
    grids: &Grids,
    from: Position,
    at: Position,
    out: bool,
) -> Option<Vec<Position>> {
    shortest_path(
        defs,
        grids,
        from,
        path_ends(defs, grids, at).into_iter(),
        out,
    )
}

/// Where a way to `at` may end: there, or beside it when nobody can stand
/// there.
pub(crate) fn path_ends(defs: &Defs, grids: &Grids, at: Position) -> Vec<Position> {
    match can_stand(defs, grids, at) {
        true => vec![at],
        false => beside(at).map(|(tile, _)| tile).collect(),
    }
}
