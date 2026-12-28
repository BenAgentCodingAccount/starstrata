//! Fun (`docs/design/mood.md`, step 2; numbers in `day.ron` `fun`).
//! [`Fun`] runs down while someone is up, and fills while they play or sit
//! at a table, best in company, and a little with every meal ([`enjoy`]).
//! Crew go and do so in the free hours of their
//! [`crate::game::clock::Schedule`] ([`play`], called by
//! `crew_plan_system`). The possessed do it with [`PlayerCommand::Play`],
//! beside the thing, and have more of it.
//!
//! What there is to do ([`Pastime`]) goes by the tile: an arcade cabinet for
//! one, with power; a card table; any other table. Nothing is kept about who
//! plays but [`Fun::at`].

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::clock::{now, slot, Schedule, Slot};
use crate::game::defs::{Defs, FunDef};
use crate::game::front::Access;
use crate::game::grid::Grids;
use crate::game::heading::Heading;
use crate::game::jobs::care::{walk, Walk};
use crate::game::jobs::{hurt_by_air, JobAssignment};
use crate::game::medical::{is_downed, is_lying, Treating};
use crate::game::orders::take_commands;
use crate::game::people::people;
use crate::game::schedule::{with_grids, TickCount};
use crate::game::sleep::{is_kept_up, is_possessed, ours, tiles_of_ours};
use crate::game::spacing::is_taken;
use crate::game::workplace::{has_site, level_of};
use crate::game::world::{Path, PlayerCommand, Position, TileKind, WorkingOn};

/// As much fun as anyone can have.
pub const FULL: u32 = 100_000;
/// How often those with nothing to do look for something, in ticks.
const LOOK_TICKS: u64 = 20;
/// How many places they try to find a way to at a time.
const TRIES: usize = 3;
/// How near others sit with someone at a table, in tiles.
const NEAR: u16 = 3;

/// How much fun someone has had lately. Saved.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fun {
    /// Up to [`FULL`].
    pub level: u32,
    /// The table or game they are at, or on their way to.
    pub at: Option<Position>,
}

impl Fun {
    /// In percent.
    pub fn pct(&self) -> u8 {
        (self.level / (FULL / 100)).min(100) as u8
    }
}

/// Something to do for fun.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pastime {
    Arcade,
    Cards,
    Sitting,
}

/// What there is to do for fun at `at`, a tile of the player's.
pub fn pastime(world: &World, grids: &Grids, at: Position) -> Option<Pastime> {
    if !grids.get(at.grid)?.owner.is_player() {
        return None;
    }
    let level = level_of(grids, at)?;
    let what = match level.tile_map.tile(at.x, at.y)? {
        TileKind::Arcade => {
            level.power.powered.binary_search(&at.xy()).ok()?;
            Pastime::Arcade
        }
        TileKind::CardTable => Pastime::Cards,
        TileKind::Table => Pastime::Sitting,
        _ => return None,
    };
    (!has_site(world, at)).then_some(what)
}

/// Where to stand for what is at `at`, and the way to face there.
fn spots(world: &World, grids: &Grids, at: Position) -> Vec<(Position, Heading)> {
    let defs = world.resource::<Defs>();
    let Some(level) = level_of(grids, at) else {
        return Vec::new();
    };
    let Some(kind) = level.tile_map.tile(at.x, at.y) else {
        return Vec::new();
    };
    let access = Access::of(defs, kind, level.tile_map.heading(at.x, at.y));
    let stands = access.stands(defs, level, at.xy()).into_iter();
    let ways = stands.filter_map(|((x, y), side)| {
        let (dx, dy) = side.offset();
        Some((at.with_xy(x, y), Heading::from_offset(-dx, -dy)?))
    });
    ways.collect()
}

/// The way `who` faces at `at`, when they stand where it is used from.
fn stands_at(world: &World, grids: &Grids, who: Entity, at: Position) -> Option<Heading> {
    let here = *world.get::<Position>(who)?;
    let spot = spots(world, grids, at).into_iter().find(|s| s.0 == here);
    spot.map(|(_, way)| way)
}

/// Whether someone but `who` is at `at` or, for a table, sits near it.
fn has_company(world: &World, who: Entity, at: Position, what: Pastime) -> bool {
    people(world).any(|other| {
        let theirs = other.get::<Fun>().and_then(|f| f.at);
        let near = theirs.is_some_and(|b| match what {
            Pastime::Sitting => {
                let off = b.x.abs_diff(at.x).max(b.y.abs_diff(at.y));
                (b.grid, b.z) == (at.grid, at.z) && off <= NEAR
            }
            _ => b == at,
        });
        other.id() != who && near
    })
}

/// How much fun `what` at `at` is for `who` each update.
fn joy(world: &World, who: Entity, at: Position, what: Pastime) -> u32 {
    let def = &world.resource::<Defs>().day.fun;
    match (what, has_company(world, who, at, what)) {
        (Pastime::Arcade, _) => def.arcade,
        (Pastime::Cards, true) => def.cards,
        (Pastime::Cards, false) => def.solitaire,
        (Pastime::Sitting, true) => def.together,
        (Pastime::Sitting, false) => def.alone,
    }
}

/// What `who` does for fun now, and where: they are at it, not on their way
/// or busy with something else.
pub fn doing(world: &World, grids: &Grids, who: Entity) -> Option<(Pastime, Position)> {
    let at = world.get::<Fun>(who)?.at?;
    let person = world.entity(who);
    let still = person.get::<Path>().is_none_or(|p| p.0.is_empty());
    if !still || person.contains::<WorkingOn>() || person.contains::<Treating>() {
        return None;
    }
    if is_lying(world, who) || is_downed(world, who) {
        return None;
    }
    stands_at(world, grids, who, at)?;
    Some((pastime(world, grids, at)?, at))
}

/// `who` has a bit of fun, of `much`.
pub fn enjoy(world: &mut World, who: Entity, much: u32) {
    if let Some(mut fun) = world.get_mut::<Fun>(who) {
        fun.level = (fun.level + much).min(FULL);
    }
}

fn set_at(world: &mut World, who: Entity, at: Option<Position>) {
    if let Some(mut fun) = world.get_mut::<Fun>(who).filter(|f| f.at != at) {
        fun.at = at;
    }
}

/// Whether `who` can begin to play at `at` from where they stand.
pub fn can_play(world: &World, grids: &Grids, who: Entity, at: Position) -> Option<Pastime> {
    world.get::<Fun>(who)?;
    stands_at(world, grids, who, at)?;
    pastime(world, grids, at)
}

/// The possessed begin to play. Then once a second whoever has just been
/// given hours to keep starts to need fun, and everyone has some or runs
/// short of it.
pub fn fun_system(world: &mut World) {
    with_grids(world, |world, grids| {
        for order in take_commands(world, |c| matches!(c, PlayerCommand::Play { .. })) {
            let PlayerCommand::Play { at } = order.command else {
                continue;
            };
            if can_play(world, grids, order.actor, at).is_some() {
                if let Some(way) = stands_at(world, grids, order.actor, at) {
                    world.entity_mut(order.actor).insert(way);
                }
                set_at(world, order.actor, Some(at));
            }
        }
        let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
        let def = world.resource::<Defs>().day.fun.clone();
        if !(tick + 1).is_multiple_of(u64::from(def.every)) {
            return;
        }
        for who in ours(world) {
            if world.get::<Fun>(who).is_none() && world.get::<Schedule>(who).is_some() {
                let level = u32::from(def.starts_at) * (FULL / 100);
                world.entity_mut(who).insert(Fun { level, at: None });
            }
            have_or_miss(world, grids, &def, who);
        }
    });
}

fn have_or_miss(world: &mut World, grids: &Grids, def: &FunDef, who: Entity) {
    let Some(at) = world.get::<Fun>(who).map(|f| f.at) else {
        return;
    };
    let possessed = is_possessed(world, who);
    // Gone from it, or back to work, they are done with it.
    let done = match possessed {
        true => at.is_some_and(|at| stands_at(world, grids, who, at).is_none()),
        false => slot(world, who) != Slot::Free || world.get::<JobAssignment>(who).is_some(),
    };
    if done {
        set_at(world, who, None);
    }
    if let Some((what, at)) = doing(world, grids, who) {
        let mut much = joy(world, who, at, what);
        if possessed {
            much = much * def.possessed_pct / 100;
        }
        enjoy(world, who, much);
    } else if !is_lying(world, who) {
        if let Some(mut fun) = world.get_mut::<Fun>(who) {
            fun.level = fun.level.saturating_sub(def.wear);
        }
    }
}

/// `who` spends a free hour on something fun. Returns whether they are at it
/// or on their way.
pub(crate) fn play(world: &mut World, grids: &Grids, who: Entity) -> bool {
    let Some(fun) = world.get::<Fun>(who).cloned() else {
        return false;
    };
    let from = u32::from(world.resource::<Defs>().day.fun.play_below) * (FULL / 100);
    let wants = match fun.at {
        // Once at it they stay until they have had enough.
        Some(_) => fun.level < FULL,
        None => fun.level < from,
    };
    if !wants || slot(world, who) != Slot::Free || is_kept_up(world, grids, who) {
        set_at(world, who, None);
        return false;
    }
    if fun.at.is_some_and(|at| go_to(world, grids, who, at)) {
        return true;
    }
    set_at(world, who, None);
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    tick.is_multiple_of(LOOK_TICKS)
        && choices(world, grids, who)
            .into_iter()
            .take(TRIES)
            .any(|at| {
                let goes = go_to(world, grids, who, at);
                if goes {
                    set_at(world, who, Some(at));
                }
                goes
            })
}

/// Have `who` walk to a free spot at `at` and face it. Whether they can.
fn go_to(world: &mut World, grids: &Grids, who: Entity, at: Position) -> bool {
    if pastime(world, grids, at).is_none() {
        return false;
    }
    let mut open = spots(world, grids, at);
    open.retain(|&(spot, _)| !is_taken(world, who, spot) && !hurt_by_air(world, grids, who, spot));
    let goals: Vec<Position> = open.iter().map(|&(spot, _)| spot).collect();
    if goals.is_empty() {
        return false;
    }
    match walk(world, grids, who, &goals) {
        Walk::NoWay => false,
        Walk::Going => true,
        Walk::There => {
            let here = world.get::<Position>(who).copied();
            if let Some(&(_, way)) = open.iter().find(|&&(spot, _)| Some(spot) == here) {
                world.entity_mut(who).insert(way);
            }
            true
        }
    }
}

/// What people feel like at this hour, so that they don't always do the same
/// and those off together do it together.
fn fancied(world: &World) -> Pastime {
    match now(world).hour % 3 {
        0 => Pastime::Cards,
        1 => Pastime::Arcade,
        _ => Pastime::Sitting,
    }
}

/// Everything there is to do: what is fancied first, then the most fun, the
/// nearer of equals.
fn choices(world: &World, grids: &Grids, who: Entity) -> Vec<Position> {
    let Some(&here) = world.get::<Position>(who) else {
        return Vec::new();
    };
    let fancied = fancied(world);
    let kinds = [TileKind::Arcade, TileKind::CardTable, TileKind::Table];
    let mut all: Vec<_> = tiles_of_ours(grids, &kinds)
        .into_iter()
        .filter_map(|at| {
            let what = pastime(world, grids, at)?;
            // One plays at a cabinet at a time.
            if what == Pastime::Arcade && has_company(world, who, at, what) {
                return None;
            }
            let off = at.x.abs_diff(here.x) + at.y.abs_diff(here.y);
            let far = (at.grid != here.grid, at.z.abs_diff(here.z), off);
            let place = (at.grid.0, at.z, at.y, at.x);
            let less = std::cmp::Reverse(joy(world, who, at, what));
            Some(((what != fancied, less, far, place), at))
        })
        .collect();
    all.sort_unstable_by_key(|&(key, _)| key);
    all.into_iter().map(|(_, at)| at).collect()
}

#[cfg(test)]
mod tests;
