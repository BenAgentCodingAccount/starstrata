//! Shooting past one's own: whom to shoot without hitting a friend, when
//! to take the risk all the same, and stepping aside for a clear shot.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::foes::{distance_sq, sees, Fighter};
use super::line_of_fire::{risk, Line, Risk};
use super::shoot::{aim_error, engage, shooting_tick};
use crate::game::defs::Defs;
use crate::game::grid::Grids;
use crate::game::guns::{ammo, stance};
use crate::game::pathfinding::find_nearest_across;
use crate::game::rng::SimRng;
use crate::game::spacing::is_taken;
use crate::game::world::{Path, Position};

/// How many places the search for a clear shot looks at: a few steps round.
const NODES: usize = 60;

/// The nearest of `seen` that `me` can shoot with nobody of theirs at
/// risk; else, on a shooting tick with an enemy close, sometimes the
/// nearest anyway (`handling.ron` `ai`). `None`: hold fire.
pub fn pick_target(
    world: &mut World,
    grids: &Grids,
    fighters: &[Fighter],
    me: &Fighter,
    seen: &[Fighter],
) -> Option<Position> {
    let spread = spread(world, me.who);
    let risk_of = |to: Position| risk(world, grids, fighters, &line(me, me.at, to, spread));
    let clear = seen.iter().find(|f| risk_of(f.at) == Risk::Clear);
    if let Some(clear) = clear {
        return Some(clear.at);
    }
    let nearest = seen.first()?.at;
    let ai = world.resource::<Defs>().handling.ai;
    let close = i64::from(ai.close_tiles);
    if distance_sq(me.at, nearest) > close * close || !shooting_tick(world, me.who) {
        return None;
    }
    let pct = match risk_of(nearest) {
        Risk::Friend => ai.friend_risk_pct,
        _ => ai.neutral_risk_pct,
    };
    let roll = world.resource_mut::<SimRng>().range(0, 99);
    (roll < u32::from(pct)).then_some(nearest)
}

/// `me`, armed, against `seen`: shoot who they safely can, else reload if
/// they must, else step aside to where they could shoot (`may_move`).
pub fn fight(
    world: &mut World,
    grids: &Grids,
    fighters: &[Fighter],
    me: &Fighter,
    seen: &[Fighter],
    may_move: bool,
) {
    let loaded = stance::shooter_in_hand(world, me.who).is_some_and(|g| ammo::can_shoot(world, g));
    let target = if loaded {
        pick_target(world, grids, fighters, me, seen)
    } else {
        seen.first().map(|f| f.at)
    };
    if let Some(target) = target {
        if may_move {
            set_path(world, me.who, Vec::new());
        }
        engage(world, me.who, target);
    } else if may_move {
        step_aside(world, grids, fighters, me, seen);
    }
}

/// Head for the nearest free tile `me` could shoot one of `seen` from.
/// They keep a way that still ends at one, and stay where there is none.
fn step_aside(
    world: &mut World,
    grids: &Grids,
    fighters: &[Fighter],
    me: &Fighter,
    seen: &[Fighter],
) {
    let spread = spread(world, me.who);
    let defs = world.resource::<Defs>();
    let range = defs.handling.ai.sight_tiles;
    let good = |p: Position| {
        !is_taken(world, me.who, p)
            && seen.iter().any(|f| {
                sees(defs, grids, p, f.at, range)
                    && risk(world, grids, fighters, &line(me, p, f.at, spread)) == Risk::Clear
            })
    };
    let end = world.get::<Path>(me.who).and_then(|p| p.0.last().copied());
    if end.is_some_and(good) {
        return;
    }
    let way = shooting_tick(world, me.who)
        .then(|| find_nearest_across(grids, defs, me.at, NODES, good))
        .flatten();
    set_path(world, me.who, way.unwrap_or_default());
}

fn line(me: &Fighter, from: Position, to: Position, spread: u32) -> Line {
    Line {
        shooter: me.id,
        side: me.side,
        from,
        to,
        spread,
    }
}

/// How far off `who`'s shots may go now: their aim and their gun.
fn spread(world: &World, who: Entity) -> u32 {
    aim_error(world, who).saturating_add(stance::spread(world, who).unwrap_or(0))
}

fn set_path(world: &mut World, who: Entity, way: Vec<Position>) {
    if let Some(mut path) = world.get_mut::<Path>(who) {
        path.0 = way;
    }
}
