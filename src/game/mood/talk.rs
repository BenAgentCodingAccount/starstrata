//! Talking someone down from a breakdown. Only the possessed do it: crew
//! never do by themselves, on purpose. Whoever talks stands next to them for a
//! while ([`Talk`], part of the talker's [`Mood`]); either moving away breaks
//! it off. The odds are `mood.ron`'s and shown before it is tried
//! ([`odds`]). Failing means a wait before anyone may try again.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use super::{breakdown, remember, Mood};
use crate::game::activity::{other as news, Tone};
use crate::game::defs::{Cause, Defs};
use crate::game::equipment::outside::in_reach;
use crate::game::medical::is_downed;
use crate::game::orders::take_commands;
use crate::game::persist_index::by_id;
use crate::game::read;
use crate::game::rng::SimRng;
use crate::game::world::{PersistId, PlayerCommand, Position};

/// Talking to someone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Talk {
    /// To whom, by `PersistId`.
    pub to: u64,
    /// Ticks still to go, and how many it takes.
    pub left: u16,
    pub total: u16,
    /// Where the two stood when it began.
    pub at: Position,
    pub to_at: Position,
}

/// The chance, in percent, that anyone talks `_to` down: all are strangers
/// so far.
pub fn odds(world: &World, _to: Entity) -> u32 {
    world.resource::<Defs>().mood.breakdown.talk_odds_pct
}

/// Whether somebody is talking to the person `id`.
pub(super) fn is_talked_to(world: &World, id: u64) -> bool {
    read::with::<Mood>(world).any(|(_, m)| m.talk.is_some_and(|t| t.to == id))
}

/// Whether `who` can talk `to` down as they stand.
fn can_talk(world: &World, who: Entity, to: Entity) -> bool {
    let listens = world.get::<Mood>(to).is_some_and(|m| m.unmoved == 0);
    let near = world
        .get::<Position>(to)
        .is_some_and(|at| in_reach(world, who, at));
    who != to
        && listens
        && near
        && breakdown::is_broken(world, to)
        && !is_downed(world, who)
        && !is_downed(world, to)
}

/// Everyone's `TalkDown` commands, then a tick of all the talking.
pub(super) fn talk_all(world: &mut World) {
    for order in take_commands(world, |c| matches!(c, PlayerCommand::TalkDown { .. })) {
        if let PlayerCommand::TalkDown { who } = order.command {
            start(world, order.actor, who);
        }
    }
    let mut talking: Vec<(u64, Entity, Talk)> = read::with::<Mood>(world)
        .filter_map(|(e, m)| Some((e.get::<PersistId>()?.0, e.id(), m.talk?)))
        .collect();
    talking.sort_unstable_by_key(|t| t.0);
    for (_, who, talk) in talking {
        go_on(world, who, talk);
    }
}

fn start(world: &mut World, who: Entity, to_id: u64) {
    let Some(to) = by_id(world, to_id).filter(|&to| can_talk(world, who, to)) else {
        return;
    };
    let places = (world.get::<Position>(who), world.get::<Position>(to));
    let (Some(&at), Some(&to_at)) = places else {
        return;
    };
    let total = world.resource::<Defs>().mood.breakdown.talk_ticks;
    if let Some(mut mood) = world.get_mut::<Mood>(who) {
        // Asked again, they go on.
        if mood.talk.is_none_or(|t| t.to != to_id) {
            mood.talk = Some(Talk {
                to: to_id,
                left: total,
                total,
                at,
                to_at,
            });
        }
    }
}

fn go_on(world: &mut World, who: Entity, mut talk: Talk) {
    let to = by_id(world, talk.to).filter(|&to| {
        world.get::<Position>(who) == Some(&talk.at)
            && world.get::<Position>(to) == Some(&talk.to_at)
            && can_talk(world, who, to)
    });
    talk.left = talk.left.saturating_sub(1);
    let goes_on = to.is_some() && talk.left > 0;
    if let Some(mut mood) = world.get_mut::<Mood>(who) {
        mood.talk = goes_on.then_some(talk);
    }
    let Some(to) = to.filter(|_| talk.left == 0) else {
        return;
    };
    let odds = odds(world, to);
    if world.resource_mut::<SimRng>().range(1, 100) <= odds {
        breakdown::recover(world, to);
        remember(world, to, Cause::TalkedDown);
        news::mood(world, to, Tone::Good, "was talked down and is back to work");
        return;
    }
    let wait = world.resource::<Defs>().mood.breakdown.talk_wait_secs;
    if let Some(mut mood) = world.get_mut::<Mood>(to) {
        mood.unmoved = wait;
    }
    news::mood(world, to, Tone::Warning, "would not listen");
}
