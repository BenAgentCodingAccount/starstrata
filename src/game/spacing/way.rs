//! Minding people on the way: not stopping where someone stands, going
//! round them, and not walking as one.

use std::collections::BTreeMap;

use super::*;
use crate::game::pathfinding::find_nearest_avoiding;
use crate::game::routine::REPLAN_DELAY_TICKS;

/// A way round someone may be this many steps longer.
const DETOUR: usize = 2;
/// How many places the search for a way round looks at.
const DETOUR_NODES: usize = 60;

/// Change the path of the walker `s`, whose next step is due, for the
/// people on it (`tiles`: everyone standing, by tile, who stays first).
pub(super) fn mind_the_way(
    world: &mut World,
    grids: &Grids,
    s: &Standing,
    tiles: &BTreeMap<Position, Vec<Standing>>,
    kept: &mut Vec<Position>,
) {
    let Some(next) = s.next else { return };
    if world.get::<StepCooldown>(s.who).is_some_and(|c| c.0 > 0) {
        return;
    }
    if falls_behind(world, s, next, tiles) {
        return;
    }
    let stays = |at: &Position| {
        tiles
            .get(at)
            .is_some_and(|on| on.iter().any(Standing::settled))
    };
    if !stays(&next) {
        return;
    }
    let path = world.get::<Path>(s.who).map_or(Vec::new(), |p| p.0.clone());
    if path.len() == 1 {
        // An order or a job picks its own place to stand.
        if world.get::<OrderQueue>(s.who).is_some() || world.get::<JobAssignment>(s.who).is_some() {
            return;
        }
        // Their own end is theirs no longer; the one standing there keeps it.
        let Some(way) = free_place(world, grids, s.who, s.at, kept, false) else {
            return;
        };
        kept.push(way.last().copied().unwrap_or(s.at));
        world.entity_mut(s.who).insert(Path(way));
        if world.get::<Routine>(s.who).is_some() {
            wait_to_search(world, s.who, REPLAN_DELAY_TICKS);
        }
        return;
    }
    let defs = world.resource::<Defs>();
    let rest = &path[1..];
    let round = find_nearest_avoiding(
        grids,
        defs,
        s.at,
        DETOUR_NODES,
        |p| stays(&p) || is_hazard_tile(world, grids, s.who, p),
        |p| rest.contains(&p),
    );
    let Some(mut round) = round else { return };
    let Some(joins) = round
        .last()
        .and_then(|end| path.iter().position(|p| p == end))
    else {
        return;
    };
    if round.len() <= joins + 1 + DETOUR {
        round.extend_from_slice(&path[joins + 1..]);
        world.entity_mut(s.who).insert(Path(round));
    }
}

/// Of several about to take the same step from the same tile, all but the
/// first wait for a step of theirs. Whether `s` does.
fn falls_behind(
    world: &mut World,
    s: &Standing,
    next: Position,
    tiles: &BTreeMap<Position, Vec<Standing>>,
) -> bool {
    let ahead = tiles.get(&s.at).is_some_and(|on| {
        on.iter()
            .any(|o| o.id < s.id && !o.settled() && o.next == Some(next))
    });
    if ahead {
        let step = world
            .get::<MoveSpeed>(s.who)
            .map_or(MoveSpeed::CREW.ticks_per_step, |m| m.ticks_per_step);
        world.entity_mut(s.who).insert(StepCooldown(step));
    }
    ahead
}
