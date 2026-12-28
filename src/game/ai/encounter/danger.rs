//! Where the player's people don't go for a while: into the view of where an
//! enemy was last seen. Jobs there are not taken, and a way that leads there
//! is stopped short of it, so nobody runs in and out of a raider's sight.

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::system::Resource;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use super::{is_arming, is_foe_about, now, times, Encounter};
use crate::game::ai::foes::{sees, Fighter};
use crate::game::defence::alarm;
use crate::game::defs::Defs;
use crate::game::grid::Grids;
use crate::game::jobs::{abort, JobAssignment, JobKind};
use crate::game::read;
use crate::game::systems::flee::{wait_to_search, FLEE_RETRY_TICKS};
use crate::game::world::{Path, Position};

/// How many steps ahead of someone are looked at.
const AHEAD: usize = 2;

/// Where enemies were last seen, worked out by the combat AI each tick for
/// what runs after it: never saved.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub struct Danger(Vec<Position>);

/// The work `who` turned back from, and until which tick they leave it. Saved.
#[derive(Component, Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnedBack(pub Vec<(Position, u64)>);

/// Look again where the enemies are, by the latest sighting of each.
pub(in crate::game::ai) fn refresh(world: &mut World, fighters: &[Fighter]) {
    let (tick, avoid) = (now(world), times(world).avoid);
    let mut last: Vec<(u64, u64, Position, Fighter)> = Vec::new();
    for me in fighters.iter().filter(|f| f.side.is_player()) {
        let Some(e) = world.get::<Encounter>(me.who) else {
            continue;
        };
        if tick < e.seen_at + avoid {
            last.push((e.foe, e.seen_at, e.foe_at, *me));
        }
    }
    // The latest of each foe, in the order of their ids.
    last.sort_by_key(|&(foe, seen, _, me)| (foe, std::cmp::Reverse(seen), me.id));
    last.dedup_by_key(|&mut (foe, ..)| foe);
    last.retain(|(_, _, at, me)| is_foe_about(world, fighters, me, *at));
    let places: Vec<Position> = last.into_iter().map(|(_, _, at, _)| at).collect();
    if world.get_resource::<Danger>().is_none_or(|d| d.0 != places) {
        world.insert_resource(Danger(places));
    }
}

/// Whether an enemy may have `at` in view.
fn is_in_view(world: &World, grids: &Grids, at: Position) -> bool {
    let Some(danger) = world.get_resource::<Danger>() else {
        return false;
    };
    let defs = world.resource::<Defs>();
    let range = defs.handling.ai.sight_tiles;
    let mut places = danger.0.iter();
    places.any(|&foe| sees(defs, grids, foe, at, range))
}

/// Whether `who` leaves work at `at` alone for now.
pub(crate) fn is_shunned(world: &World, grids: &Grids, who: Entity, at: Position) -> bool {
    let tick = now(world);
    let turned = world.get::<TurnedBack>(who);
    turned.is_some_and(|t| t.0.iter().any(|&(p, until)| p == at && tick < until))
        || is_in_view(world, grids, at)
}

/// `who`, from out of the enemy's view, is about to walk into it: they stop,
/// and leave the job they did it for. Not to a fire or for a gun, not to
/// fight, and not with the alarm on. Returns whether they stopped.
pub(crate) fn stop_short(world: &mut World, grids: &Grids, who: Entity) -> bool {
    let quiet = world
        .get_resource::<Danger>()
        .is_none_or(|d| d.0.is_empty());
    if quiet || alarm(world) || is_arming(world, who) {
        return false;
    }
    let job = world.get::<JobAssignment>(who).map(|a| a.job);
    if matches!(job, Some(JobKind::Arm { .. } | JobKind::FightFire { .. })) {
        return false;
    }
    let Some(&here) = world.get::<Position>(who) else {
        return false;
    };
    let ahead: Vec<Position> = world
        .get::<Path>(who)
        .map(|p| p.0.iter().take(AHEAD).copied().collect())
        .unwrap_or_default();
    let into = ahead.iter().any(|&p| is_in_view(world, grids, p));
    if !into || is_in_view(world, grids, here) {
        return false;
    }
    if let Some(job) = job {
        let tick = now(world);
        let mut turned = world.get::<TurnedBack>(who).cloned().unwrap_or_default();
        turned.0.retain(|&(_, until)| tick < until);
        turned.0.push((job.start(), tick + times(world).avoid));
        world.entity_mut(who).insert(turned);
        abort(world, who);
    }
    super::stop(world, who);
    wait_to_search(world, who, FLEE_RETRY_TICKS);
    true
}

/// Whether anyone remembers an enemy now.
pub(in crate::game::ai) fn anyone(world: &World) -> bool {
    read::with::<Encounter>(world).next().is_some()
}
