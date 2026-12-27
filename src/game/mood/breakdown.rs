//! Breakdowns: what very low mood comes to (`mood.ron` `breakdown`).
//!
//! Below `below` someone is warned about at once, and after `warn_secs` of it
//! each second may be the one they break ([`brood`]). It passes with time and
//! leaves them lighter ([`Cause::LetOut`]). Until then they take no jobs, no
//! orders and no notice of the alarm; [`act`] (called by `crew_plan_system`)
//! says what they do instead. Bad air and enemies in sight still move them.
//!
//! Nobody breaks down while possessed, and somebody broken does as the
//! player says for as long as they are possessed ([`is_broken`]).

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use super::{remember, Mood};
use crate::game::activity::{other as news, Tone};
use crate::game::attack::Attack;
pub use crate::game::defs::BreakKind;
use crate::game::defs::{Cause, Defs};
use crate::game::engine::PossessedActor;
use crate::game::grid::Grids;
use crate::game::jobs::{self, JobAssignment};
use crate::game::looting::Looting;
use crate::game::medical::{is_downed, DamageKind, Treating};
use crate::game::pawn_orders::{beside, path_to, GraceWait, OrderQueue};
use crate::game::rng::SimRng;
use crate::game::routine::{Phase, SHIFT_TICKS};
use crate::game::schedule::TickCount;
use crate::game::structure_damage::hit_tile;
use crate::game::workplace::level_of;
use crate::game::world::{Path, PersistId, Position, Routine, WorkingOn};

/// How far someone smashing things looks for them, in tiles.
const SMASH_REACH: u16 = 12;
/// How often they look for the next.
const SMASH_LOOK_TICKS: u64 = 10;
/// This much over `below`, mood is no longer near breaking.
const CLEAR_BY: u8 = 3;

/// Someone broken down. Part of [`Mood`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Breakdown {
    pub kind: BreakKind,
    /// Seconds until it passes.
    pub left: u32,
}

/// Whether `who` is broken down and does as they like.
pub fn is_broken(world: &World, who: Entity) -> bool {
    breakdown(world, who).is_some() && !is_possessed(world, who)
}

/// `who`'s breakdown, possessed or not.
pub fn breakdown(world: &World, who: Entity) -> Option<Breakdown> {
    world.get::<Mood>(who)?.broken
}

fn is_possessed(world: &World, who: Entity) -> bool {
    let possessed = world.get_resource::<PossessedActor>();
    possessed.is_some_and(|p| p.0 == Some(who))
}

/// A second of `who`'s misery: a breakdown wears off, or comes nearer.
pub(super) fn brood(world: &mut World, who: Entity) {
    let def = &world.resource::<Defs>().mood.breakdown;
    let (below, warn, risk) = (def.below, def.warn_secs, def.risk_permille);
    let Some(mut mood) = world.get_mut::<Mood>(who) else {
        return;
    };
    mood.unmoved = mood.unmoved.saturating_sub(1);
    if let Some(broken) = &mut mood.broken {
        broken.left = broken.left.saturating_sub(1);
        if broken.left == 0 {
            recover(world, who);
            news::mood(world, who, Tone::Good, "has pulled themselves together");
        }
        return;
    }
    let points = mood.points();
    if points >= below {
        if points >= below.saturating_add(CLEAR_BY) {
            mood.low = 0;
        }
        return;
    }
    mood.low = mood.low.saturating_add(1);
    let low = mood.low;
    if low == 1 {
        news::mood(world, who, Tone::Warning, "is close to breaking down");
    }
    if low > warn && !is_possessed(world, who) && !is_downed(world, who) {
        let roll = world.resource_mut::<SimRng>().range(1, 1000);
        if roll <= risk {
            let kind = pick(world);
            break_down(world, who, kind);
        }
    }
}

/// Which breakdown it is, by the kinds' weights.
fn pick(world: &mut World) -> BreakKind {
    let kinds = world.resource::<Defs>().mood.breakdown.kinds.clone();
    let total = kinds.iter().map(|k| k.weight).sum();
    let mut roll = world.resource_mut::<SimRng>().range(1, total);
    for kind in &kinds {
        if roll <= kind.weight {
            return kind.kind;
        }
        roll -= kind.weight;
    }
    BreakKind::Refuse
}

/// `who` breaks down: they drop what they were doing and were told to.
pub fn break_down(world: &mut World, who: Entity, kind: BreakKind) {
    let def = world.resource::<Defs>().mood.breakdown.kind(kind).clone();
    let left = world.resource_mut::<SimRng>().range(def.secs.0, def.secs.1);
    jobs::abort(world, who);
    let mut person = world.entity_mut(who);
    person.remove::<(OrderQueue, GraceWait, WorkingOn, Treating, Looting)>();
    if let Some(mut path) = person.get_mut::<Path>() {
        path.0.clear();
    }
    if let Some(mut mood) = person.get_mut::<Mood>() {
        mood.broken = Some(Breakdown { kind, left });
        mood.low = 0;
    }
    news::mood(world, who, Tone::Bad, &format!("broke down: {}", def.words));
}

/// `who`'s breakdown is over, and they feel the better for it.
pub(super) fn recover(world: &mut World, who: Entity) {
    if let Some(mut mood) = world.get_mut::<Mood>(who) {
        mood.broken = None;
        mood.low = 0;
        mood.unmoved = 0;
    }
    // What the breakdown had them at.
    jobs::abort(world, who);
    remember(world, who, Cause::LetOut);
}

/// A tick of `who`'s breakdown. Returns whether it took the tick; else they
/// go home and stay there, as their routine does it.
pub(crate) fn act(world: &mut World, grids: &mut Grids, who: Entity) -> bool {
    let Some(broken) = breakdown(world, who) else {
        return false;
    };
    // Somebody talks to them: they stand still for it.
    let me = world.get::<PersistId>(who).map(|p| p.0);
    if me.is_some_and(|id| super::talk::is_talked_to(world, id)) {
        if let Some(mut path) = world.get_mut::<Path>(who) {
            path.0.clear();
        }
        return true;
    }
    let busy = match broken.kind {
        BreakKind::Refuse => false,
        BreakKind::Binge => {
            if world.get::<JobAssignment>(who).is_none() {
                jobs::meals::binge(world, grids, who);
            }
            world.get::<JobAssignment>(who).is_some() && jobs::work(world, grids, who)
        }
        BreakKind::Smash => smash(world, grids, who),
    };
    if !busy {
        if let Some(mut routine) = world.get_mut::<Routine>(who) {
            routine.phase = Phase::Home;
            routine.phase_ticks_left = SHIFT_TICKS;
        }
    }
    busy
}

/// `who` goes for the nearest thing that can be smashed and hits it. Returns
/// whether there is one, or they are on their way.
fn smash(world: &mut World, grids: &mut Grids, who: Entity) -> bool {
    let Some(&here) = world.get::<Position>(who) else {
        return false;
    };
    let defs = world.resource::<Defs>();
    let def = &defs.mood.breakdown;
    let (every, blow) = (u64::from(def.smash_ticks), def.smash_blow);
    let smashable = |at: Position| {
        let owned = grids.get(at.grid).is_some_and(|g| g.owner.is_player());
        let kind = level_of(grids, at).and_then(|l| l.tile_map.tile(at.x, at.y));
        owned && kind.is_some_and(|k| def.smashes.contains(&k))
    };
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    let near = beside(here).find(|&(at, _)| smashable(at));
    if let Some((at, facing)) = near {
        if let Some(mut path) = world.get_mut::<Path>(who) {
            path.0.clear();
        }
        // `beside` gives the way back to here from there.
        if let Some(facing) = facing {
            world.entity_mut(who).insert(facing.opposite());
        }
        if tick.is_multiple_of(every) {
            let _ = hit_tile(world, grids, at, Attack::new(blow, DamageKind::Brute));
        }
        return true;
    }
    if world.get::<Path>(who).is_some_and(|p| !p.0.is_empty()) {
        return true;
    }
    if !tick.is_multiple_of(SMASH_LOOK_TICKS) {
        return true;
    }
    let mut found: Vec<(u16, u16, u16)> = Vec::new();
    for y in here.y.saturating_sub(SMASH_REACH)..=here.y.saturating_add(SMASH_REACH) {
        for x in here.x.saturating_sub(SMASH_REACH)..=here.x.saturating_add(SMASH_REACH) {
            if smashable(here.with_xy(x, y)) {
                found.push((x.abs_diff(here.x) + y.abs_diff(here.y), y, x));
            }
        }
    }
    found.sort_unstable();
    // The nearest few only: a search each.
    let mut ways = found.into_iter().take(4);
    let way = ways.find_map(|(_, y, x)| path_to(defs, grids, here, here.with_xy(x, y), false));
    let Some(way) = way else {
        return false;
    };
    if let Some(mut path) = world.get_mut::<Path>(who) {
        path.0 = way;
    }
    true
}
