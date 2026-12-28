//! What the player's people nobody possesses do about an enemy they see, or
//! hear someone shout about (`docs/design/reactions.md`; numbers in
//! `morale.ron`). They roll once for it ([`Reaction`]) and keep to that until
//! no enemy has been seen for a while, in an [`Encounter`]:
//!
//! - **Fight:** they fetch arms ([`is_arming`], [`crate::game::jobs::arms`]),
//!   go where the enemy was last seen, wait there, look for it
//!   ([`patrol`]), and go back to work with the gun on them for a while.
//! - **Back off:** out of sight, then only work the enemy can't see
//!   ([`danger`]).
//! - **Panic:** out of sight for longer.
//!
//! Badly hurt, someone fighting rolls again, once, and mostly falls back.
//! While the alarm is on [`crate::game::defence`] says who fights; only that
//! last roll still counts.

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::With;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use super::angle::fight;
use super::combat::Engaged;
use super::foes::{distance_sq, sees, Fighter};
use super::hide::hide;
use crate::game::activity::{did, Topic};
use crate::game::defence::{alarm, is_armed, UnderArms};
use crate::game::defs::{Defs, EncounterTimes, Skill};
use crate::game::engine::PossessedActor;
use crate::game::grid::Grids;
use crate::game::jobs::board::SUPPLY_LOOK_TICKS;
use crate::game::jobs::{abort, JobAssignment, JobKind};
use crate::game::medical::{is_downed, Body};
use crate::game::mood::breakdown::is_broken;
use crate::game::morale::{self, Nerve};
use crate::game::names::full_name;
use crate::game::pawn_orders::{path_to, OrderQueue};
use crate::game::schedule::TickCount;
use crate::game::skills::Skills;
use crate::game::sound::{hears, Sound};
use crate::game::world::{Heading, Path, Position};

pub mod danger;
mod patrol;
#[cfg(test)]
mod tests;

/// What someone made up their mind to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reaction {
    Fight,
    BackOff,
    Panic,
}

/// How far someone who fights has got, with no enemy in sight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Search {
    /// On their way to where it was last seen.
    Seek,
    /// Waiting for it to show again, until this tick.
    Hold(u64),
    /// Looking for it, until this tick.
    Patrol(u64),
    /// Back at work, still armed.
    Over,
}

/// Someone's brush with an enemy. Saved.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Encounter {
    pub reaction: Reaction,
    /// The enemy, by `PersistId`, and where it was last seen.
    pub foe: u64,
    pub foe_at: Position,
    /// The tick it began, and the one an enemy was last seen in (or told of).
    pub since: u64,
    pub seen_at: u64,
    pub search: Search,
    /// Where they have looked for it, and are going to look.
    pub looked: Vec<Position>,
    /// Badly hurt, whether they fight on; `None` until it came to that.
    pub fights_on: Option<bool>,
}

fn now(world: &World) -> u64 {
    world.get_resource::<TickCount>().map_or(0, |t| t.0)
}

fn times(world: &World) -> EncounterTimes {
    world.resource::<Defs>().morale.times
}

/// Whether `who` makes ready to fight, or is looking for the enemy, and
/// should be fetching arms.
pub fn is_arming(world: &World, who: Entity) -> bool {
    let encounter = world.get::<Encounter>(who);
    encounter.is_some_and(|e| e.reaction == Reaction::Fight && e.search != Search::Over)
}

/// Whether `who` is too frightened to do anything about an enemy.
pub fn is_panicking(world: &World, who: Entity) -> bool {
    let encounter = world.get::<Encounter>(who);
    encounter.is_some_and(|e| e.reaction == Reaction::Panic)
}

/// Whether `who` was hurt badly enough to have had enough of fighting.
pub fn has_had_enough(world: &World, who: Entity) -> bool {
    let encounter = world.get::<Encounter>(who);
    encounter.is_some_and(|e| e.fights_on == Some(false))
}

/// Whether anyone hostile to `side`'s people is up and about on `grid`.
fn is_foe_about(world: &World, fighters: &[Fighter], me: &Fighter, at: Position) -> bool {
    let foes = fighters.iter().filter(|f| me.side.is_hostile_to(f.side));
    let mut near = foes.filter(|f| f.at.grid == at.grid);
    near.any(|f| !is_downed(world, f.who))
}

/// `me`, one of the player's with no orders, does something about the enemies
/// they see (`seen`, the nearest first, none of them down), or about one they
/// remember.
pub(super) fn respond(
    world: &mut World,
    grids: &Grids,
    fighters: &[Fighter],
    me: &Fighter,
    seen: &[Fighter],
) {
    if let Some(foe) = seen.first() {
        notice(world, grids, fighters, me, foe);
    }
    let Some(encounter) = world.get::<Encounter>(me.who).cloned() else {
        return;
    };
    let armed = is_armed(world, me.who);
    if armed && !seen.is_empty() {
        test_nerve(world, fighters, me);
    }
    if alarm(world) {
        return under_alarm(world, grids, fighters, me, seen, armed);
    }
    let reaction = world.get::<Encounter>(me.who).map(|e| e.reaction);
    match reaction.unwrap_or(encounter.reaction) {
        Reaction::Fight if seen.is_empty() => search(world, grids, fighters, me, &encounter, armed),
        Reaction::Fight if armed => {
            engage(world, me.who, true);
            fight(world, grids, fighters, me, seen, true);
        }
        Reaction::Fight => fetch_arms(world, grids, me, seen),
        _ if !seen.is_empty() => {
            engage(world, me.who, true);
            hide(world, grids, me.who, seen);
        }
        reaction => lie_low(world, grids, fighters, me, &encounter, reaction),
    }
}

/// The alarm says who fights: those with a gun who still have it in them.
fn under_alarm(
    world: &mut World,
    grids: &Grids,
    fighters: &[Fighter],
    me: &Fighter,
    seen: &[Fighter],
    armed: bool,
) {
    if seen.is_empty() {
        let last = world.get::<Encounter>(me.who).map_or(0, |e| e.seen_at);
        if now(world) >= last + times(world).forget {
            world.entity_mut(me.who).remove::<Encounter>();
        }
        return;
    }
    engage(world, me.who, true);
    if armed && !has_had_enough(world, me.who) {
        fight(world, grids, fighters, me, seen, true);
    } else {
        hide(world, grids, me.who, seen);
    }
}

/// `who` leaves what they do and is the combat AI's this tick.
fn engage(world: &mut World, who: Entity, foe_seen: bool) {
    abort(world, who);
    world.entity_mut(who).insert(Engaged { foe_seen });
}

/// `me` sees `foe`: it is where they remember it from now on, and the first
/// time they make up their mind and shout, so those who hear it do too. Who
/// is already out to fight goes by the latest shout.
fn notice(world: &mut World, grids: &Grids, fighters: &[Fighter], me: &Fighter, foe: &Fighter) {
    let first = world.get::<Encounter>(me.who).is_none();
    see(world, fighters, me, foe);
    if alarm(world) {
        return;
    }
    let possessed = world.get_resource::<PossessedActor>().and_then(|p| p.0);
    let others = fighters.iter().filter(|f| {
        f.who != me.who && f.side.is_player() && possessed != Some(f.who) && f.at.grid == me.at.grid
    });
    for other in others {
        let known = world.get::<Encounter>(other.who).map(|e| e.reaction);
        let tell = match known {
            None => first,
            Some(reaction) => reaction == Reaction::Fight,
        };
        let deaf = !tell
            || is_downed(world, other.who)
            || is_broken(world, other.who)
            || world.get::<OrderQueue>(other.who).is_some();
        if !deaf && hears(world, grids, Sound::Shout, me.at, other.who) {
            see(world, fighters, other, foe);
        }
    }
}

/// `me` knows of `foe` now.
fn see(world: &mut World, fighters: &[Fighter], me: &Fighter, foe: &Fighter) {
    let tick = now(world);
    let hold = tick + times(world).hold;
    let armed = is_armed(world, me.who);
    if let Some(mut encounter) = world.get_mut::<Encounter>(me.who) {
        encounter.foe = foe.id;
        encounter.foe_at = foe.at;
        encounter.seen_at = tick;
        encounter.looked.clear();
        encounter.search = match armed {
            true => Search::Hold(hold),
            false => Search::Seek,
        };
        return;
    }
    let reaction = make_up_mind(world, fighters, me, foe);
    let encounter = Encounter {
        reaction,
        foe: foe.id,
        foe_at: foe.at,
        since: tick,
        seen_at: tick,
        search: if armed {
            Search::Hold(hold)
        } else {
            Search::Seek
        },
        looked: Vec::new(),
        fights_on: None,
    };
    world.entity_mut(me.who).insert(encounter);
    if alarm(world) {
        return;
    }
    let what = match reaction {
        Reaction::Fight if armed => "stands to fight",
        Reaction::Fight => "goes for a weapon",
        Reaction::BackOff => "backs off from an enemy",
        Reaction::Panic => "panics at the sight of an enemy",
    };
    if reaction == Reaction::Fight && !armed {
        let mut under = world.get::<UnderArms>(me.who).cloned().unwrap_or_default();
        under.fitted = false;
        under.stand_down = false;
        world.entity_mut(me.who).insert(under);
    }
    let text = format!("{} {what}", full_name(world, me.who));
    did(world, me.who, Topic::Combat, text);
}

/// What it adds to `me`'s nerve, mood, traits and numbers together, against
/// `foe` and those near it.
fn nerve(world: &World, fighters: &[Fighter], me: &Fighter, foe: Position) -> i32 {
    let defs = world.resource::<Defs>();
    let range = i64::from(defs.handling.ai.sight_tiles);
    let near = |f: &&Fighter, at: Position| {
        (f.at.grid, f.at.z) == (at.grid, at.z)
            && distance_sq(f.at, at) <= range * range
            && !is_downed(world, f.who)
    };
    let ours = fighters.iter().filter(|f| f.side == me.side);
    let ours = ours.filter(|f| near(f, me.at)).count();
    let theirs = fighters.iter().filter(|f| me.side.is_hostile_to(f.side));
    let theirs = theirs.filter(|f| near(f, foe)).count();
    morale::nerve(world, me.who, Nerve::Fight) + morale::numbers(defs, ours, theirs)
}

/// Fight, back off or panic: those trained for it or with a gun fight, the
/// rest roll.
fn make_up_mind(world: &mut World, fighters: &[Fighter], me: &Fighter, foe: &Fighter) -> Reaction {
    let level = world
        .get::<Skills>(me.who)
        .map_or(0, |s| s.level(Skill::Combat));
    let trained = level >= world.resource::<Defs>().handling.alarm.fighter_level;
    if trained || is_armed(world, me.who) {
        return Reaction::Fight;
    }
    let def = world.resource::<Defs>().morale.react;
    let nerve = nerve(world, fighters, me, foe.at);
    let fight = def.fight + i32::from(level) * def.per_level + nerve;
    if morale::roll(world, fight) {
        return Reaction::Fight;
    }
    // Of all, not only of those who don't fight.
    let rest = (100 - fight.clamp(0, 95)).max(1);
    let panic = (def.panic - nerve / 2) * 100 / rest;
    match morale::roll(world, panic) {
        true => Reaction::Panic,
        false => Reaction::BackOff,
    }
}

/// `me`, fighting: badly hurt, they find out once whether they go on.
fn test_nerve(world: &mut World, fighters: &[Fighter], me: &Fighter) {
    let Some(encounter) = world.get::<Encounter>(me.who) else {
        return;
    };
    let foe = encounter.foe_at;
    if encounter.fights_on.is_some() || !is_badly_hurt(world, me.who) {
        return;
    }
    let odds = world.resource::<Defs>().morale.hurt.fight_on + nerve(world, fighters, me, foe);
    let on = morale::roll(world, odds);
    if let Some(mut encounter) = world.get_mut::<Encounter>(me.who) {
        encounter.fights_on = Some(on);
        if !on {
            encounter.reaction = Reaction::BackOff;
        }
    }
    let what = match on {
        true => "is badly hurt, and fights on",
        false => "is badly hurt and falls back",
    };
    let text = format!("{} {what}", full_name(world, me.who));
    did(world, me.who, Topic::Combat, text);
}

fn is_badly_hurt(world: &World, who: Entity) -> bool {
    let defs = world.resource::<Defs>();
    let below = i64::from(defs.medical.health) * i64::from(defs.morale.hurt.below) / 100;
    let body = world.get::<Body>(who);
    body.is_some_and(|b| i64::from(b.health(&defs.medical)) < below)
}

/// `me` fights and has nothing to do it with: they go for a gun, out of the
/// enemies' sight while they don't know of one. With none to be had they
/// back off after all.
fn fetch_arms(world: &mut World, grids: &Grids, me: &Fighter, seen: &[Fighter]) {
    let job = world.get::<JobAssignment>(me.who).map(|a| a.job);
    if matches!(job, Some(JobKind::Arm { .. })) {
        return;
    }
    if world.get::<UnderArms>(me.who).is_none_or(|u| u.fitted) {
        if let Some(mut encounter) = world.get_mut::<Encounter>(me.who) {
            encounter.reaction = Reaction::BackOff;
        }
    }
    if !seen.is_empty() {
        abort(world, me.who);
        hide(world, grids, me.who, seen);
    }
    // Free on the ticks arms are handed out in.
    if !now(world).is_multiple_of(SUPPLY_LOOK_TICKS) {
        engage_softly(world, me.who, !seen.is_empty());
    }
}

/// As [`engage`], keeping their way.
fn engage_softly(world: &mut World, who: Entity, foe_seen: bool) {
    if world.get::<JobAssignment>(who).is_some() {
        abort(world, who);
    }
    world.entity_mut(who).insert(Engaged { foe_seen });
}

/// `me` fights, with no enemy in sight.
fn search(
    world: &mut World,
    grids: &Grids,
    fighters: &[Fighter],
    me: &Fighter,
    encounter: &Encounter,
    armed: bool,
) {
    let (tick, times) = (now(world), times(world));
    if encounter.search == Search::Over {
        if tick >= encounter.seen_at + times.armed {
            stand_down(world, me.who);
        }
        return;
    }
    if !is_foe_about(world, fighters, me, encounter.foe_at) {
        return set_search(world, me.who, Search::Over);
    }
    if !armed {
        return fetch_arms(world, grids, me, &[]);
    }
    // The rest of the arms come first.
    let job = world.get::<JobAssignment>(me.who).map(|a| a.job);
    let fitted = world.get::<UnderArms>(me.who).is_none_or(|u| u.fitted);
    if matches!(job, Some(JobKind::Arm { .. })) && !fitted {
        return;
    }
    engage_softly(world, me.who, false);
    match encounter.search {
        Search::Seek => seek(world, grids, me, encounter.foe_at),
        Search::Hold(until) if tick < until => {
            stop(world, me.who);
            face(world, me, encounter.foe_at);
        }
        Search::Hold(_) => set_search(world, me.who, Search::Patrol(tick + times.patrol)),
        Search::Patrol(until) if tick < until => patrol::walk(world, grids, me, encounter.foe_at),
        Search::Patrol(_) | Search::Over => set_search(world, me.who, Search::Over),
    }
}

/// Go where the enemy was last seen, then wait there.
fn seek(world: &mut World, grids: &Grids, me: &Fighter, at: Position) {
    let close = me.at.grid == at.grid && me.at.z == at.z && distance_sq(me.at, at) <= 2;
    let under_way = world.get::<Path>(me.who).is_some_and(|p| !p.0.is_empty());
    if !close && under_way {
        return;
    }
    let way = match close {
        true => None,
        false => path_to(world.resource::<Defs>(), grids, me.at, at, false),
    };
    match way.filter(|w| !w.is_empty()) {
        Some(way) => set_path(world, me.who, way),
        None => {
            let until = now(world) + times(world).hold;
            set_search(world, me.who, Search::Hold(until));
        }
    }
}

fn set_search(world: &mut World, who: Entity, search: Search) {
    if let Some(mut encounter) = world.get_mut::<Encounter>(who) {
        encounter.search = search;
    }
    if search == Search::Over {
        stop(world, who);
    }
}

fn set_path(world: &mut World, who: Entity, way: Vec<Position>) {
    if let Some(mut path) = world.get_mut::<Path>(who) {
        path.0 = way;
    }
}

fn stop(world: &mut World, who: Entity) {
    set_path(world, who, Vec::new());
}

/// `me` looks toward `at`, on their level.
fn face(world: &mut World, me: &Fighter, at: Position) {
    let dx = i32::from(at.x) - i32::from(me.at.x);
    let dy = i32::from(at.y) - i32::from(me.at.y);
    let (dx, dy) = match dx.abs() >= dy.abs() {
        true => (dx.signum() as i8, 0),
        false => (0, dy.signum() as i8),
    };
    if let (Some(way), Some(mut heading)) = (
        Heading::from_offset(dx, dy),
        world.get_mut::<Heading>(me.who),
    ) {
        *heading = way;
    }
}

/// It is long over: the arms they fetched go back, unless they were told to
/// keep them.
fn stand_down(world: &mut World, who: Entity) {
    world.entity_mut(who).remove::<Encounter>();
    if let Some(mut under) = world.get_mut::<UnderArms>(who) {
        under.stand_down = !under.told;
    }
}

/// `me` backs off or panics, with no enemy in sight: they get away and keep
/// out of its view for a while, then go back to work.
fn lie_low(
    world: &mut World,
    grids: &Grids,
    fighters: &[Fighter],
    me: &Fighter,
    encounter: &Encounter,
    reaction: Reaction,
) {
    let (tick, times) = (now(world), times(world));
    if !is_foe_about(world, fighters, me, encounter.foe_at)
        || tick >= encounter.seen_at + times.forget
    {
        // Someone who still has a gun of the ship's puts it away.
        return stand_down(world, me.who);
    }
    let until = match reaction {
        Reaction::Panic => (encounter.since + times.panic).max(encounter.seen_at + times.back_off),
        _ => encounter.seen_at + times.back_off,
    };
    if tick >= until {
        return;
    }
    engage_softly(world, me.who, false);
    let range = world.resource::<Defs>().handling.ai.sight_tiles;
    let still = world.get::<Path>(me.who).is_none_or(|p| p.0.is_empty());
    if still
        && sees(
            world.resource::<Defs>(),
            grids,
            encounter.foe_at,
            me.at,
            range,
        )
    {
        let ghost = Fighter {
            at: encounter.foe_at,
            ..*me
        };
        hide(world, grids, me.who, &[ghost]);
    }
}

/// With nobody left to fight anywhere, everyone's encounter winds down.
pub(super) fn wind_down(world: &mut World) {
    let mut all = world.query_filtered::<Entity, With<Encounter>>();
    let all: Vec<Entity> = all.iter(world).collect();
    let (tick, times) = (now(world), times(world));
    for who in all {
        let Some(encounter) = world.get::<Encounter>(who) else {
            continue;
        };
        let armed = encounter.reaction == Reaction::Fight;
        if armed && tick < encounter.seen_at + times.armed {
            if encounter.search != Search::Over {
                set_search(world, who, Search::Over);
            }
        } else {
            stand_down(world, who);
        }
    }
}
