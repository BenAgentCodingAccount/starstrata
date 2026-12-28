//! Morgue trays, incinerators and ejection chutes: what is in them, and
//! working them.
//!
//! Each has one entity with a [`Holder`] on its tile, made when something
//! is first done with it and gone with the tile, when all in it drops on
//! the floor. What is inside has no `Position`, so nothing that works by
//! tiles finds it: no job counts it, nobody loots it, and it does not decay
//! ([`is_kept_cold`]).
//!
//! All are used from their front. Things go in off the tile in front: a
//! drawer slid out lays what is in it there, and takes the body and the
//! loose things there back in when it is slid in; the other two are loaded
//! from there. The living are never put in anything. A chute shoots them out
//! from where they lie, or stand, in front of it.
//!
//! [`holder_system`] takes the `Holder` and `ThrowOut` commands, burns, shoots out, and
//! shows on the tile whether one is open or at work (`TileState::Working`).

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use super::{def, flung, gone, is_dead, is_own, note, remains};
use crate::game::activity::{did, happened, Tone, Topic};
use crate::game::allegiance::allegiance_of;
use crate::game::atmosphere::Gas;
use crate::game::defs::Defs;
use crate::game::equipment::outside::in_reach;
use crate::game::grid::Grids;
use crate::game::heading::Heading;
use crate::game::medical::{is_downed, Body, Lying, Treating};
use crate::game::mood::{everyone_remembers, Cause};
use crate::game::names::full_name;
use crate::game::orders::take_commands;
use crate::game::persist_index::by_id;
use crate::game::pull::Pulling;
use crate::game::read;
use crate::game::reservations::ReservedFor;
use crate::game::schedule::{with_grids, TickCount};
use crate::game::spawn_with_id;
use crate::game::spots::Spot;
use crate::game::systems::notify;
use crate::game::workplace::level_of;
use crate::game::world::{
    Item, Path, PersistId, PlayerCommand, Position, TileKind, TileState, WorkingOn,
};

/// What one is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Drawers,
    Incinerator,
    Chute,
}

impl Kind {
    pub fn of(tile: TileKind) -> Option<Self> {
        match tile {
            TileKind::MorgueDrawers => Some(Self::Drawers),
            TileKind::Incinerator => Some(Self::Incinerator),
            TileKind::EjectionChute => Some(Self::Chute),
            _ => None,
        }
    }

    pub fn tile(self) -> TileKind {
        match self {
            Self::Drawers => TileKind::MorgueDrawers,
            Self::Incinerator => TileKind::Incinerator,
            Self::Chute => TileKind::EjectionChute,
        }
    }
}

/// What is in one drawer, or in the chamber of one of the others, by
/// `PersistId`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Slot {
    pub body: Option<u64>,
    pub things: Vec<u64>,
    /// The tick the body went in.
    pub since: u64,
}

impl Slot {
    pub fn is_empty(&self) -> bool {
        self.body.is_none() && self.things.is_empty()
    }

    /// Everything in it.
    fn all(&self) -> impl Iterator<Item = u64> + '_ {
        self.body.into_iter().chain(self.things.iter().copied())
    }
}

/// What a morgue tray, an incinerator or a chute holds and does. Saved.
#[derive(Component, Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Holder {
    /// Its drawers, top to bottom; the one chamber of the others.
    pub slots: Vec<Slot>,
    /// The drawer that is out.
    pub open: Option<u8>,
    /// Ticks until the open drawer shuts by itself, the fire is out, or the
    /// chute goes off; 0 when none of these is on.
    pub left: u16,
    /// Who the chute is about to shoot out alive.
    pub rider: Option<u64>,
}

/// Something to do with one, by whoever is at its front.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HolderAct {
    /// Slide this drawer out, and in whichever is out.
    Open(u8),
    /// Slide the open drawer in, with what lies in front.
    Shut,
    /// Put in the body and the things that lie in front, or are pulled.
    Load,
    /// Take it all out again.
    Unload,
    /// Light the incinerator, or shoot out what is in the chute.
    Run,
    /// Shoot themselves out of the chute.
    Climb,
}

/// The kind of the one at `at`, and the tile in front of it.
pub fn front(grids: &Grids, at: Position) -> Option<(Kind, Position)> {
    let map = &level_of(grids, at)?.tile_map;
    let kind = Kind::of(map.tile(at.x, at.y)?)?;
    let (x, y) = map.heading(at.x, at.y).step(at.x, at.y)?;
    map.in_bounds(x, y).then_some((kind, at.with_xy(x, y)))
}

fn unit(world: &World, at: Position) -> Option<Entity> {
    read::with_both::<Holder, Position>(world)
        .find(|&(_, _, &p)| p == at)
        .map(|(e, ..)| e.id())
}

/// What the one of `kind` at `at` holds and does.
pub fn holder(world: &World, kind: Kind, at: Position) -> Holder {
    let kept = unit(world, at).and_then(|u| world.get::<Holder>(u).cloned());
    let mut kept = kept.unwrap_or_default();
    let slots = match kind {
        Kind::Drawers => usize::from(def(world).drawers),
        _ => 1,
    };
    if kept.slots.len() < slots {
        kept.slots.resize_with(slots, Slot::default);
    }
    kept
}

fn keep(world: &mut World, at: Position, now: Holder) {
    match unit(world, at) {
        Some(unit) => {
            world.entity_mut(unit).insert(now);
        }
        None => {
            spawn_with_id(world, (at, now));
        }
    }
}

/// How many more bodies the one of `kind` at `at` takes, though nothing is
/// put into one at work.
pub fn room(world: &World, kind: Kind, at: Position) -> usize {
    let holder = holder(world, kind, at);
    match kind {
        Kind::Drawers => holder.slots.iter().filter(|s| s.is_empty()).count(),
        _ => usize::from(holder.left == 0 && holder.slots[0].is_empty()),
    }
}

/// STUB: whether `body` is kept from decaying, as in a morgue drawer. For
/// when bodies and organs decay.
pub fn is_kept_cold(world: &World, body: u64) -> bool {
    let mut holders = read::with::<Holder>(world);
    holders.any(|(_, h)| h.slots.len() > 1 && h.slots.iter().any(|s| s.body == Some(body)))
}

pub(super) fn tick(world: &World) -> u64 {
    world.get_resource::<TickCount>().map_or(0, |t| t.0)
}

/// `what` leaves the tile it is on, and all that has to do with being there.
pub(super) fn lift(world: &mut World, what: Entity) {
    let id = world.get::<PersistId>(what).map(|p| p.0);
    let pulls = |p: &Pulling| Some(p.0) == id;
    let pullers: Vec<Entity> = read::with::<Pulling>(world)
        .filter(|(_, p)| pulls(p))
        .map(|(e, _)| e.id())
        .collect();
    for puller in pullers {
        world.entity_mut(puller).remove::<Pulling>();
    }
    if let Some(mut path) = world.get_mut::<Path>(what) {
        path.0.clear();
    }
    world.entity_mut(what).remove::<(
        Position,
        Lying,
        Pulling,
        WorkingOn,
        Treating,
        ReservedFor,
        Spot,
    )>();
}

/// The dead who lie at `at`, by `PersistId`.
pub(crate) fn dead_at(world: &World, at: Position) -> Vec<Entity> {
    lying_at::<Body>(world, at, |body| body.dead)
}

pub(crate) fn things_at(world: &World, at: Position) -> Vec<Entity> {
    lying_at::<Item>(world, at, |_| true)
}

fn lying_at<C: Component>(world: &World, at: Position, is: impl Fn(&C) -> bool) -> Vec<Entity> {
    let mut found: Vec<(u64, Entity)> = read::with_both::<C, Position>(world)
        .filter(|(_, c, p)| **p == at && is(c))
        .filter_map(|(e, ..)| Some((e.get::<PersistId>()?.0, e.id())))
        .collect();
    found.sort_unstable();
    found.into_iter().map(|(_, e)| e).collect()
}

/// Put `body` into `slot`.
fn put_body(world: &mut World, slot: &mut Slot, kind: Kind, body: Entity) {
    let Some(id) = world.get::<PersistId>(body).map(|p| p.0) else {
        return;
    };
    let at = world.get::<Position>(body).copied();
    slot.body = Some(id);
    slot.since = tick(world);
    let laid = remains(world, body).laid;
    lift(world, body);
    if kind != Kind::Drawers || laid {
        return;
    }
    note(world, body, |r| {
        r.laid = true;
        r.fate = None;
    });
    if let Some(at) = at {
        let text = format!("{} was laid in the morgue", full_name(world, body));
        happened(world, at, Topic::Other, Tone::Plain, text);
    }
    if is_own(world, body) {
        everyone_remembers(world, Cause::LaidToRest, Some(body));
    }
}

/// Put what lies at `front` into `slot`: a body, where it has none, and with
/// `things` the loose things.
fn fill(world: &mut World, slot: &mut Slot, kind: Kind, front: Position, things: bool) {
    if slot.body.is_none() {
        if let Some(&body) = dead_at(world, front).first() {
            put_body(world, slot, kind, body);
        }
    }
    if things {
        for thing in things_at(world, front) {
            if let Some(id) = world.get::<PersistId>(thing).map(|p| p.0) {
                lift(world, thing);
                slot.things.push(id);
            }
        }
    }
}

/// Lay all of `slot` out at `at`.
fn empty(world: &mut World, slot: &mut Slot, at: Position) {
    for id in slot.all().collect::<Vec<_>>() {
        if let Some(e) = by_id(world, id) {
            world.entity_mut(e).insert(at);
        }
    }
    *slot = Slot::default();
}

/// Slide the drawer that is out in.
fn shut(world: &mut World, holder: &mut Holder, front: Position, things: bool) {
    holder.left = 0;
    let Some(open) = holder.open.take() else {
        return;
    };
    if let Some(slot) = holder.slots.get_mut(usize::from(open)) {
        fill(world, slot, Kind::Drawers, front, things);
    }
}

/// Crew put `body`, which is in their reach, into the one at `at`: into a
/// free drawer, which shuts behind it, else the chamber, which then does its
/// work; the living are shot out of a chute. Returns whether it took them.
pub(crate) fn put_in(world: &mut World, grids: &Grids, at: Position, body: Entity) -> bool {
    let Some((kind, front)) = front(grids, at) else {
        return false;
    };
    let mut now = holder(world, kind, at);
    if room(world, kind, at) == 0 {
        return false;
    }
    match kind {
        Kind::Drawers => {
            shut(world, &mut now, front, true);
            let Some(free) = now.slots.iter().position(Slot::is_empty) else {
                keep(world, at, now);
                return false;
            };
            // Whoever else lay there would go in in their place.
            for other in dead_at(world, front) {
                if other != body {
                    let slot = &mut now.slots[free];
                    put_body(world, slot, kind, other);
                    keep(world, at, now);
                    return true;
                }
            }
            lift(world, body);
            world.entity_mut(body).insert(front);
            now.open = Some(free as u8);
            now.left = def(world).shut_after;
        }
        _ if !is_powered(grids, at) => return false,
        Kind::Chute if !is_dead(world, body) => {
            now.rider = world.get::<PersistId>(body).map(|p| p.0);
            now.left = def(world).eject_after;
        }
        _ => {
            put_body(world, &mut now.slots[0], kind, body);
            now.left = run_ticks(world, kind);
        }
    }
    keep(world, at, now);
    true
}

pub fn run_ticks(world: &World, kind: Kind) -> u16 {
    match kind {
        Kind::Drawers => 0,
        Kind::Incinerator => def(world).burn_ticks,
        Kind::Chute => def(world).eject_after,
    }
}

pub fn is_powered(grids: &Grids, at: Position) -> bool {
    level_of(grids, at).is_some_and(|l| l.power.powered.binary_search(&at.xy()).is_ok())
}

/// The way out of the chute at `at`, and the tile behind it, if nothing is
/// built there.
pub fn way_out(grids: &Grids, at: Position) -> Option<Heading> {
    let map = &level_of(grids, at)?.tile_map;
    let out = map.heading(at.x, at.y).opposite();
    let behind = out.step(at.x, at.y).and_then(|(x, y)| map.tile(x, y));
    behind
        .is_none_or(|k| matches!(k, TileKind::Space | TileKind::Open))
        .then_some(out)
}

/// Holder system: everyone's `Holder` command, then a tick of each, by tile.
pub fn holder_system(world: &mut World) {
    let orders = take_commands(world, |c| {
        matches!(
            c,
            PlayerCommand::Holder { .. } | PlayerCommand::ThrowOut { .. }
        )
    });
    let mut all: Vec<Position> = read::with_both::<Holder, Position>(world)
        .map(|(_, _, &at)| at)
        .collect();
    if orders.is_empty() && all.is_empty() {
        return;
    }
    with_grids(world, |world, grids| {
        for order in orders {
            if let PlayerCommand::Holder { at, act } = order.command {
                if let Err(why) = work(world, grids, order.actor, at, act) {
                    notify(world, order.actor, why);
                }
                all.push(at);
            }
            if let PlayerCommand::ThrowOut { target } = order.command {
                if let Err(why) = throw_out(world, grids, order.actor, target) {
                    notify(world, order.actor, why);
                }
            }
        }
        all.sort_unstable_by_key(|at| (at.grid, at.z, at.y, at.x));
        all.dedup();
        for at in all {
            progress(world, grids, at);
        }
    });
}

/// `who` throws what is called `target` into the space beside them.
fn throw_out(
    world: &mut World,
    grids: &Grids,
    who: Entity,
    target: u64,
) -> Result<(), &'static str> {
    let what =
        by_id(world, target).filter(|&w| world.get::<Item>(w).is_some() || is_dead(world, w));
    let what = what.ok_or("It is gone")?;
    let near = |world: &World| {
        let at = world.get::<Position>(what)?;
        (in_reach(world, who, at) && !is_downed(world, who)).then_some(())
    };
    near(world).ok_or("Too far away")?;
    let here = *world.get::<Position>(who).ok_or("Too far away")?;
    let way = super::places::way_off(grids, world.resource(), here);
    let way = way.ok_or("There is no open space beside you")?;
    super::errand::throw(world, grids, who, what, here, way);
    Ok(())
}

/// `who` does `act` with the one at `at`. Says why when they can't.
fn work(
    world: &mut World,
    grids: &Grids,
    who: Entity,
    at: Position,
    act: HolderAct,
) -> Result<(), &'static str> {
    let (kind, front) = front(grids, at).ok_or("It is gone")?;
    if !in_reach(world, who, &front) || is_downed(world, who) {
        return Err("Too far away");
    }
    let mut now = holder(world, kind, at);
    let at_work = kind != Kind::Drawers && now.left > 0;
    if at_work {
        return Err("It is at work");
    }
    let blocked = level_of(grids, front).is_none_or(|l| l.tile_map.is_blocked(front.x, front.y));
    match act {
        HolderAct::Open(n) if kind == Kind::Drawers => {
            if blocked {
                return Err("Something is in the way");
            }
            shut(world, &mut now, front, true);
            let slot = now.slots.get_mut(usize::from(n)).ok_or("No such drawer")?;
            empty(world, slot, front);
            now.open = Some(n);
        }
        HolderAct::Shut if kind == Kind::Drawers => {
            bring(world, who, front);
            shut(world, &mut now, front, true);
        }
        HolderAct::Load if kind != Kind::Drawers => {
            bring(world, who, front);
            fill(world, &mut now.slots[0], kind, front, true);
            if now.slots[0].is_empty() {
                return Err("Nothing lies in front of it");
            }
        }
        HolderAct::Unload if kind != Kind::Drawers => {
            if blocked {
                return Err("Something is in the way");
            }
            empty(world, &mut now.slots[0], front);
        }
        HolderAct::Run if kind != Kind::Drawers => {
            // Whom they pull, alive and an enemy, goes out as they are.
            let pulled = world.get::<Pulling>(who).map(|p| p.0);
            let alive = pulled.and_then(|id| by_id(world, id));
            let alive = alive.filter(|&e| kind == Kind::Chute && may_eject(world, who, e));
            if now.slots[0].is_empty() && alive.is_none() {
                return Err("There is nothing in it");
            }
            can_run(grids, kind, at)?;
            now.rider = alive.and(pulled);
            now.left = run_ticks(world, kind);
            let text = format!("{} set off {}", full_name(world, who), told(world, kind));
            did(world, who, Topic::Other, text);
        }
        HolderAct::Climb if kind == Kind::Chute => {
            can_run(grids, kind, at)?;
            now.rider = world.get::<PersistId>(who).map(|p| p.0);
            now.left = run_ticks(world, kind);
        }
        _ => return Err("It can't do that"),
    }
    keep(world, at, now);
    Ok(())
}

fn told(world: &World, kind: Kind) -> String {
    let name = &world.resource::<Defs>().tile(kind.tile()).name;
    format!("the {}", name.to_lowercase())
}

/// Whether `who` may have `whom`, who lives, shot into space: an enemy who
/// is down.
fn may_eject(world: &World, who: Entity, whom: Entity) -> bool {
    let hostile = allegiance_of(world, who).is_hostile_to(allegiance_of(world, whom));
    !is_dead(world, whom) && hostile && is_downed(world, whom)
}

/// Whether it can do its work now; why not when it can't.
pub fn can_run(grids: &Grids, kind: Kind, at: Position) -> Result<(), &'static str> {
    if !is_powered(grids, at) {
        return Err("It has no power");
    }
    if kind == Kind::Chute && way_out(grids, at).is_none() {
        return Err("Something is built behind it");
    }
    Ok(())
}

/// The dead or the thing `who` pulls comes to lie at `front`, if it is
/// beside that.
fn bring(world: &mut World, who: Entity, front: Position) {
    let pulled = world.get::<Pulling>(who).and_then(|p| by_id(world, p.0));
    let Some(it) = pulled.filter(|&it| world.get::<Item>(it).is_some() || is_dead(world, it))
    else {
        return;
    };
    let near = |p: &Position| {
        (p.grid, p.z) == (front.grid, front.z)
            && p.x.abs_diff(front.x) <= 1
            && p.y.abs_diff(front.y) <= 1
    };
    if world.get::<Position>(it).is_some_and(near) {
        world.entity_mut(it).insert(front);
        world.entity_mut(who).remove::<Pulling>();
    }
}

/// A tick of the one at `at`.
fn progress(world: &mut World, grids: &mut Grids, at: Position) {
    let Some((kind, front)) = front(grids, at) else {
        // Its tile went: all there was in it lies there now.
        if let Some(unit) = unit(world, at) {
            let mut held = world.get::<Holder>(unit).cloned().unwrap_or_default();
            for slot in &mut held.slots {
                empty(world, slot, at);
            }
            world.despawn(unit);
        }
        return;
    };
    let mut now = holder(world, kind, at);
    let before = now.clone();
    if now.left > 0 {
        match kind {
            Kind::Drawers => {
                now.left -= 1;
                if now.left == 0 {
                    shut(world, &mut now, front, false);
                }
            }
            _ if !is_powered(grids, at) => {}
            Kind::Incinerator => {
                now.left -= 1;
                fumes(world, grids, front);
                if now.left == 0 {
                    burnt(world, &mut now.slots[0], front);
                }
            }
            Kind::Chute => {
                now.left -= 1;
                if now.left == 0 {
                    shoot(world, grids, &mut now, at, front);
                }
            }
        }
    }
    let on = now.open.is_some() || (kind != Kind::Drawers && now.left > 0);
    if now != before {
        keep(world, at, now);
    }
    let level = grids.get_mut(at.grid).and_then(|g| g.level_mut(at.z));
    if let Some(level) = level {
        let state = Some(TileState::Working { on });
        if level.tile_map.state(at.x, at.y) != state {
            let _ = level
                .tile_map
                .set_state(at.x, at.y, TileState::Working { on });
        }
    }
}

/// What the fire lets out in front of it.
fn fumes(world: &World, grids: &mut Grids, front: Position) {
    let (co2, heat) = (def(world).burn_co2, def(world).burn_heat);
    let level = grids.get_mut(front.grid).and_then(|g| g.level_mut(front.z));
    if let Some(level) = level {
        level.atmos.add_gas(front.x, front.y, Gas::CO2, co2);
        level.atmos.add_heat(front.x, front.y, heat);
    }
}

fn burnt(world: &mut World, slot: &mut Slot, front: Position) {
    for id in slot.all().collect::<Vec<_>>() {
        let Some(it) = by_id(world, id) else {
            continue;
        };
        if world.get::<Body>(it).is_some() {
            let text = format!("{} was burnt to ashes", full_name(world, it));
            happened(world, front, Topic::Other, Tone::Plain, text);
        }
        gone(world, it);
    }
    *slot = Slot::default();
}

/// The chute goes off: all that is in it flies off, and who waits before it
/// drifts away, with a puff of the room's air.
fn shoot(world: &mut World, grids: &mut Grids, now: &mut Holder, at: Position, front: Position) {
    let rider = now.rider.take().and_then(|id| by_id(world, id));
    let Some(out) = way_out(grids, at) else {
        return;
    };
    let name = |world: &World, e| full_name(world, e);
    for id in now.slots[0].all().collect::<Vec<_>>() {
        let Some(it) = by_id(world, id) else {
            continue;
        };
        if world.get::<Body>(it).is_some() {
            let text = format!("{} was shot into space", name(world, it));
            happened(world, front, Topic::Other, Tone::Plain, text);
        }
        flung::fling(world, grids, it, at, out);
    }
    now.slots[0] = Slot::default();
    if let Some(rider) = rider.filter(|&r| in_reach(world, r, &front)) {
        let text = format!("{} was shot into space", name(world, rider));
        happened(world, front, Topic::Other, Tone::Warning, text);
        lift(world, rider);
        world.entity_mut(rider).insert(at);
        let speed = def(world).fling_speed / 4;
        let (dx, dy) = out.offset();
        let push = (i64::from(dx) * speed, i64::from(dy) * speed);
        crate::game::spacewalk::push_off::eject(world, grids, rider, push);
    }
    let most = def(world).puff;
    let level = grids.get_mut(front.grid).and_then(|g| g.level_mut(front.z));
    if let Some(level) = level {
        for &gas in Gas::ALL {
            level.atmos.take_gas(front.x, front.y, gas, most);
        }
    }
}
