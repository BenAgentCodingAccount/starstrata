//! Tiredness and sleep (`docs/design/mood.md`, step 2; numbers in `day.ron`
//! `rest`). [`Rest`] runs down while someone is up and fills while they
//! sleep. Crew go to bed in the hours their [`crate::game::clock::Schedule`]
//! has for it ([`turn_in`]), or when they can't go on ([`is_spent`]); an
//! order, a job for them, the alarm, a fire, bad air, an enemy or real hunger
//! gets them up ([`sleeps_on`]). Both are called by `crew_plan_system`.
//!
//! Each has a bunk of their own, the nearest nobody has, until it is given to
//! another ([`give_bunk`]). Without one they sleep on the floor. A new game
//! starts with everyone's bunk given out and the night shift abed
//! ([`settle_in`]).
//!
//! Whoever the player gets up short of their sleep, by an order or by
//! possessing them ([`rouse`]), minds it.
//!
//! The possessed sleep by lying down, and rest faster than crew. Nothing
//! makes them. Only those who keep hours tire, so nobody does in the scenes
//! tests are made of.

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::ai::Engaged;
use crate::game::allegiance::allegiance_of;
use crate::game::clock::{now, slot, Schedule, Slot, HOURS};
use crate::game::defence::alarm;
use crate::game::defs::{Cause, DayDef, Defs};
use crate::game::engine::PossessedActor;
use crate::game::equipment::outside::in_reach;
use crate::game::fire::extinguish::on_players_grids;
use crate::game::grid::Grids;
use crate::game::jobs::care::{walk, Walk};
use crate::game::jobs::{hurt_by_air, JobAssignment};
use crate::game::medical::hunger::{appetite, Appetite};
use crate::game::medical::{is_downed, is_lying, lying_on, rest, Body, Lying};
use crate::game::mood::{breakdown::is_broken, remember};
use crate::game::orders::take_commands;
use crate::game::pawn_orders::OrderQueue;
use crate::game::people::people;
use crate::game::schedule::{with_grids, TickCount};
use crate::game::spacing::is_taken;
use crate::game::workplace::level_of;
use crate::game::world::{Path, PersistId, PlayerCommand, Position, Routine, TileKind};

/// Fully rested.
pub const RESTED: u32 = 100_000;
/// How often those without a bunk look for one, in ticks.
const BUNK_LOOK_TICKS: u64 = 100;

/// How rested someone is, and where they sleep. Saved.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rest {
    /// Up to [`RESTED`].
    pub level: u32,
    /// Crew who went to bed. (The possessed sleep whenever they lie.)
    pub asleep: bool,
    pub bunk: Option<Position>,
}

impl Rest {
    /// In percent.
    pub fn pct(&self) -> u8 {
        (self.level / (RESTED / 100)).min(100) as u8
    }
}

pub(crate) fn is_possessed(world: &World, who: Entity) -> bool {
    let possessed = world.get_resource::<PossessedActor>();
    possessed.is_some_and(|p| p.0 == Some(who))
}

/// Whether `who` sleeps now.
pub fn is_asleep(world: &World, who: Entity) -> bool {
    let sleeper = world.get::<Rest>(who);
    sleeper.is_some_and(|r| {
        world.get::<Lying>(who).is_some() && (r.asleep || is_possessed(world, who))
    })
}

/// Whether `who` can't go on: they take no work, and sleep whatever the hour.
pub fn is_spent(world: &World, who: Entity) -> bool {
    let least = u32::from(world.resource::<Defs>().day.rest.spent_below) * (RESTED / 100);
    world.get::<Rest>(who).is_some_and(|r| r.level < least)
}

/// Whether `at` is a bunk of the player's.
pub fn is_bunk(grids: &Grids, at: Position) -> bool {
    let kind = level_of(grids, at).and_then(|l| l.tile_map.tile(at.x, at.y));
    kind == Some(TileKind::Bunk) && grids.get(at.grid).is_some_and(|g| g.owner.is_player())
}

/// Whose bunk the one at `at` is.
pub fn owner_of(world: &World, at: Position) -> Option<Entity> {
    ours(world).into_iter().find(|&who| {
        let rest = world.get::<Rest>(who);
        rest.is_some_and(|r| r.bunk == Some(at))
    })
}

/// The bunk at `at` is `who`'s from now on; whoever had it gets theirs, if
/// they had one.
pub fn give_bunk(world: &mut World, at: Position, who: Entity) {
    let before = owner_of(world, at);
    let Some(mut rest) = world.get_mut::<Rest>(who) else {
        return;
    };
    let old = rest.bunk.replace(at);
    if let Some(mut rest) = before
        .filter(|&other| other != who)
        .and_then(|other| world.get_mut::<Rest>(other))
    {
        rest.bunk = old;
    }
}

/// The player's living people, by `PersistId`.
pub(crate) fn ours(world: &World) -> Vec<Entity> {
    let mut all: Vec<(u64, Entity)> = people(world)
        .filter(|e| e.get::<Body>().is_some_and(|b| !b.dead))
        .filter(|e| allegiance_of(world, e.id()).is_player())
        .filter_map(|e| Some((e.get::<PersistId>()?.0, e.id())))
        .collect();
    all.sort_unstable();
    all.into_iter().map(|(_, who)| who).collect()
}

/// How rested someone is who has kept `schedule` until `hour`.
fn rested_at(def: &DayDef, schedule: &Schedule, hour: u8) -> u32 {
    let sleeps = |back: usize| {
        let at = (usize::from(hour) + HOURS - back) % HOURS;
        schedule.0[at] == Slot::Sleep
    };
    let per_hour = u64::from(def.hour_ticks) / u64::from(def.rest.every);
    let abed = sleeps(1);
    let hours = (1..=HOURS).take_while(|&back| sleeps(back) == abed).count() as u64;
    let changed = |rate: u32| (hours * per_hour * u64::from(rate)).min(u64::from(RESTED)) as u32;
    match abed {
        // As they went to bed, and since.
        true => (RESTED / 5 + changed(def.rest.sleep)).min(RESTED),
        // However little they sleep, nobody starts out spent.
        false => (RESTED - changed(def.rest.tire)).max(RESTED / 5),
    }
}

/// Bunks taken by hand. Then once a second: whoever has just been given hours
/// to keep starts to tire, everyone tires or rests, and those without a bunk
/// look for one.
pub fn sleep_system(world: &mut World) {
    with_grids(world, |world, grids| {
        for order in take_commands(world, |c| matches!(c, PlayerCommand::TakeBunk { .. })) {
            if let PlayerCommand::TakeBunk { at } = order.command {
                if is_bunk(grids, at) && in_reach(world, order.actor, &at) {
                    give_bunk(world, at, order.actor);
                }
            }
        }
        let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
        let day = world.resource::<Defs>().day.clone();
        if !(tick + 1).is_multiple_of(u64::from(day.rest.every)) {
            return;
        }
        let ours = ours(world);
        for &who in &ours {
            let new = world.get::<Rest>(who).is_none();
            if let Some(schedule) = world.get::<Schedule>(who).filter(|_| new).copied() {
                let level = rested_at(&day, &schedule, now(world).hour);
                world.entity_mut(who).insert(Rest {
                    level,
                    ..Rest::default()
                });
            }
            tire_or_rest(world, grids, &day, who);
        }
        find_bunks(world, grids, &ours, tick);
    });
}

/// The bunks that are somebody's.
fn taken_bunks(world: &World) -> Vec<Position> {
    let all = ours(world).into_iter();
    all.filter_map(|who| world.get::<Rest>(who)?.bunk).collect()
}

/// A new game's first moment: everyone who keeps hours is as rested as those
/// make them, has a bunk if there is one, and is asleep in it if this is
/// their night.
pub(crate) fn settle_in(world: &mut World) {
    with_grids(world, |world, grids| {
        let day = world.resource::<Defs>().day.clone();
        let hour = now(world).hour;
        let mut all = ours(world);
        all.retain(|&who| {
            let Some(schedule) = world.get::<Schedule>(who).copied() else {
                return false;
            };
            world.entity_mut(who).insert(Rest {
                level: rested_at(&day, &schedule, hour),
                ..Rest::default()
            });
            true
        });
        hand_out(world, grids, &all, &[]);
        for who in all {
            let bunk = world.get::<Rest>(who).and_then(|r| r.bunk);
            let Some(bunk) = bunk.filter(|_| is_bedtime(world, who)) else {
                continue;
            };
            if is_possessed(world, who) || is_downed(world, who) {
                continue;
            }
            world.entity_mut(who).insert(bunk);
            go_to_sleep(world, who);
        }
    });
}

/// Whether `who` should be in bed by the hour, and is tired enough for it.
fn is_bedtime(world: &World, who: Entity) -> bool {
    is_tired_enough(world, who) && slot(world, who) == Slot::Sleep
}

/// Whether `who` is tired enough to go to bed.
fn is_tired_enough(world: &World, who: Entity) -> bool {
    let below = u32::from(world.resource::<Defs>().day.rest.bed_below) * (RESTED / 100);
    world.get::<Rest>(who).is_some_and(|r| r.level < below)
}

/// `who` lies down where they are and sleeps.
fn go_to_sleep(world: &mut World, who: Entity) {
    if let Some(mut path) = world.get_mut::<Path>(who) {
        path.0.clear();
    }
    rest(world, who, true);
    if let Some(mut rest) = world.get_mut::<Rest>(who) {
        rest.asleep = true;
    }
}

fn tire_or_rest(world: &mut World, grids: &Grids, day: &DayDef, who: Entity) {
    let asleep = is_asleep(world, who);
    let possessed = is_possessed(world, who);
    let in_bed = world
        .get::<Position>(who)
        .is_some_and(|&at| lies_soft(grids, at));
    let Some(mut rest) = world.get_mut::<Rest>(who) else {
        return;
    };
    if asleep {
        let mut gain = day.rest.sleep;
        if !in_bed {
            gain = gain * day.rest.floor_pct / 100;
        }
        if possessed {
            gain = gain * day.rest.possessed_pct / 100;
        }
        rest.level = (rest.level + gain).min(RESTED);
    } else {
        rest.level = rest.level.saturating_sub(day.rest.tire);
    }
}

/// Whether someone lying at `at` has a bed under them.
fn lies_soft(grids: &Grids, at: Position) -> bool {
    let kind = level_of(grids, at).and_then(|l| l.tile_map.tile(at.x, at.y));
    matches!(kind, Some(TileKind::Bunk | TileKind::MedicalBed))
}

/// Those of `ours` whose bunk is gone have none, and now and then those
/// without take the nearest that is nobody's.
fn find_bunks(world: &mut World, grids: &Grids, ours: &[Entity], tick: u64) {
    let mut without = Vec::new();
    let mut taken = Vec::new();
    for &who in ours {
        let Some(bunk) = world.get::<Rest>(who).map(|r| r.bunk) else {
            continue;
        };
        match bunk.filter(|&at| is_bunk(grids, at)) {
            Some(at) => taken.push(at),
            None => {
                without.push(who);
                if let Some(mut rest) = world.get_mut::<Rest>(who).filter(|_| bunk.is_some()) {
                    rest.bunk = None;
                }
            }
        }
    }
    if ((tick + 1) / 10).is_multiple_of(BUNK_LOOK_TICKS / 10) {
        hand_out(world, grids, &without, &taken);
    }
}

/// Each of `without` takes the nearest bunk that is not `taken`, while there
/// are any.
fn hand_out(world: &mut World, grids: &Grids, without: &[Entity], taken: &[Position]) {
    if without.is_empty() {
        return;
    }
    let mut free = tiles_of_ours(grids, &[TileKind::Bunk]);
    free.retain(|at| !taken.contains(at));
    for &who in without {
        let Some(&here) = world.get::<Position>(who) else {
            continue;
        };
        // The nearest; ties go by place.
        let key = |&i: &usize| {
            let at = free[i];
            let off = at.x.abs_diff(here.x) + at.y.abs_diff(here.y);
            let place = (at.grid.0, at.z, at.y, at.x);
            (at.grid != here.grid, at.z.abs_diff(here.z), off, place)
        };
        let Some(i) = (0..free.len()).min_by_key(key) else {
            return;
        };
        let at = free.swap_remove(i);
        if let Some(mut rest) = world.get_mut::<Rest>(who) {
            rest.bunk = Some(at);
        }
    }
}

/// Every tile of one of `kinds` on the player's grids.
pub(crate) fn tiles_of_ours(grids: &Grids, kinds: &[TileKind]) -> Vec<Position> {
    let mut out = Vec::new();
    for grid in grids.iter().filter(|g| g.owner.is_player()) {
        for (z, level) in grid.levels.iter() {
            let map = &level.tile_map;
            for y in 0..map.height() {
                let row = (0..map.width())
                    .filter(|&x| map.tile(x, y).is_some_and(|kind| kinds.contains(&kind)));
                out.extend(row.map(|x| Position::new(grid.id, x, y, z)));
            }
        }
    }
    out
}

/// Whether something keeps `who` from their bed, or from having fun: they are needed, or not
/// safe.
pub(crate) fn is_kept_up(world: &World, grids: &Grids, who: Entity) -> bool {
    let person = world.entity(who);
    let here = person.get::<Position>().copied();
    person.contains::<OrderQueue>()
        || person.contains::<JobAssignment>()
        || person.contains::<Engaged>()
        || is_broken(world, who)
        || alarm(world)
        || appetite(world, who) >= Appetite::Weak
        || here.is_none_or(|at| hurt_by_air(world, grids, who, at))
        || !on_players_grids(world, grids).is_empty()
}

/// A tick of `who`'s sleep. Returns whether they sleep on; else they are up.
pub(crate) fn sleeps_on(world: &mut World, grids: &Grids, who: Entity) -> bool {
    let Some(level) = world.get::<Rest>(who).filter(|r| r.asleep).map(|r| r.level) else {
        return false;
    };
    let up_from = u32::from(world.resource::<Defs>().day.rest.up_from) * (RESTED / 100);
    let slept = level >= RESTED || (level >= up_from && slot(world, who) != Slot::Sleep);
    if is_lying(world, who) && !slept && !is_kept_up(world, grids, who) {
        return true;
    }
    get_up(world, grids, who);
    if !slept && world.entity(who).contains::<OrderQueue>() {
        mind_waking(world, who);
    }
    false
}

/// The player possesses `who`: asleep, they get up at once. The downed lie on.
pub(crate) fn rouse(world: &mut World, who: Entity) {
    let asleep = world.get::<Rest>(who).is_some_and(|r| r.asleep);
    if !asleep || is_downed(world, who) {
        return;
    }
    with_grids(world, |world, grids| get_up(world, grids, who));
    mind_waking(world, who);
}

/// `who` sleeps no more and gets up, minding it if they lay on the floor.
fn get_up(world: &mut World, grids: &Grids, who: Entity) {
    if let Some(mut rest) = world.get_mut::<Rest>(who) {
        rest.asleep = false;
    }
    rest(world, who, false);
    let here = world.get::<Position>(who).copied();
    if here.is_some_and(|at| !lies_soft(grids, at)) {
        remember(world, who, Cause::SleptOnFloor);
    }
}

/// `who` was woken by the player: they mind, unless they could not have gone
/// to bed as rested as they are.
fn mind_waking(world: &mut World, who: Entity) {
    if is_tired_enough(world, who) {
        remember(world, who, Cause::WokenEarly);
    }
}

/// `who` goes to bed when it is time. Returns whether they are on their way
/// there or in it.
pub(crate) fn turn_in(world: &mut World, grids: &Grids, who: Entity) -> bool {
    let Some(sleeper) = world.get::<Rest>(who).cloned() else {
        return false;
    };
    if !(is_bedtime(world, who) || is_spent(world, who))
        || is_kept_up(world, grids, who)
        || is_downed(world, who)
    {
        return false;
    }
    let free = |at: &Position| lying_on(world, *at).is_none_or(|other| other == who);
    let bunk = sleeper.bunk.filter(free);
    let there = match bunk.map(|at| walk(world, grids, who, &[at])) {
        Some(Walk::Going) => return true,
        Some(Walk::There) => true,
        // No bunk to get to: the floor, once they are home. But first any
        // that nobody has.
        Some(Walk::NoWay) | None => {
            let floor = can_lie_here(world, grids, who);
            if floor && sleeper.bunk.is_none() {
                hand_out(world, grids, &[who], &taken_bunks(world));
                if world.get::<Rest>(who).is_some_and(|r| r.bunk.is_some()) {
                    return true;
                }
            }
            floor
        }
    };
    if there {
        go_to_sleep(world, who);
    }
    there
}

/// Whether `who` can lie down on the floor where they are: at home, on
/// nothing but floor, and not on top of anyone.
fn can_lie_here(world: &World, grids: &Grids, who: Entity) -> bool {
    let Some(&at) = world.get::<Position>(who) else {
        return false;
    };
    let routine = world.get::<Routine>(who);
    let home = routine.and_then(|r| world.resource::<Defs>().routine(r.def_index));
    let is_home = home.is_none_or(|def| {
        let spot = def.home;
        spot.grid == at.grid.0 && spot.z == at.z && spot.room.contains(at.x, at.y)
    });
    let kind = level_of(grids, at).and_then(|l| l.tile_map.tile(at.x, at.y));
    is_home
        && kind == Some(TileKind::Floor)
        && !is_taken(world, who, at)
        && lying_on(world, at).is_none()
}

#[cfg(test)]
mod tests;
