//! Micrometeoroids: every week or two a few stones hit the player's station
//! (`docs/design/meteoroids.md`, numbers in `threats.ron` `meteoroids`).
//! They come in from one side in a straight line, and each hits the first
//! solid thing of the hull in its lane ([`lane`]) as any attack does: what
//! breaks, leaks, burns and gets planned to be mended is up to the systems
//! that see to those. A powered sensor of the player's sees them coming.

use bevy_ecs::system::Resource;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::activity::other as news;
use crate::game::attack::Attack;
use crate::game::defs::Defs;
use crate::game::grid::{GridId, Grids};
use crate::game::heading::Heading;
use crate::game::medical::DamageKind;
use crate::game::raid::menace::target;
use crate::game::rng::SimRng;
use crate::game::schedule::{with_grids, TickCount};
use crate::game::sector::SectorId;
use crate::game::sensors::sees_stones;
use crate::game::structure_damage::hit_tile;
use crate::game::world::Position;

mod lane;
#[cfg(test)]
mod tests;

/// When the next ones come, and those on their way. Saved.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meteoroids {
    /// Ticks until the next are picked; `None` while it is too early in a
    /// game for any.
    pub wait: Option<u32>,
    pub coming: Option<Shower>,
}

/// A few stones on their way.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shower {
    pub grid: GridId,
    pub z: i16,
    /// The way they fly, over the grid.
    pub way: Heading,
    /// The column (flying north or south) or row each flies along.
    pub lanes: Vec<u16>,
    /// Ticks until they hit.
    pub left: u32,
    /// Whether the player's sensors have seen them.
    pub seen: bool,
}

/// How far to either side of the first stone the others fly, in tiles.
const SPREAD: u32 = 3;
/// How many lanes are tried for one with nothing in the way.
const TRIES: usize = 24;

/// Meteoroid system: a tick nearer to the next stones, or to their hitting.
pub fn meteoroid_system(world: &mut World) {
    let Some(mut state) = world.get_resource::<Meteoroids>().cloned() else {
        return;
    };
    if let Some(shower) = &mut state.coming {
        shower.left = shower.left.saturating_sub(1);
        if shower.left > 0 {
            with_grids(world, |world, grids| look_out(world, grids, shower));
        }
        if shower.left == 0 {
            let shower = state.coming.take().expect("it was there");
            with_grids(world, |world, grids| hit(world, grids, &shower));
            state.wait = Some(until_next(world));
        }
    } else if let Some(left) = state.wait {
        state.wait = Some(left.saturating_sub(1));
        if left <= 1 {
            state.coming = with_grids(world, pick);
            state.wait = Some(until_next(world));
        }
    } else {
        let def = world.resource::<Defs>().threats.meteoroids;
        let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
        if tick >= u64::from(def.calm_ticks) {
            // Somewhere within as long as the times between them differ.
            let most = def.every_ticks.1 - def.every_ticks.0;
            state.wait = Some(world.resource_mut::<SimRng>().range(1, most.max(1)));
        }
    }
    *world.resource_mut::<Meteoroids>() = state;
}

/// Ticks from one shower to picking the next.
fn until_next(world: &mut World) -> u32 {
    let def = world.resource::<Defs>().threats.meteoroids;
    let (least, most) = def.every_ticks;
    world.resource_mut::<SimRng>().range(least, most)
}

/// Stones for the station the player's people live in; `None` with nobody
/// there, or no side of it open to space.
pub(crate) fn pick(world: &mut World, grids: &mut Grids) -> Option<Shower> {
    let grid = grids.get(target(world, grids)?)?;
    let def = world.resource::<Defs>().threats.meteoroids;
    world.resource_scope::<SimRng, _>(|world, mut rng| {
        let defs = world.resource::<Defs>();
        let mut open = lane::all(defs, grid);
        let mut tries = TRIES;
        while !open.is_empty() && tries > 0 {
            tries -= 1;
            let lane = open.swap_remove(rng.range(0, open.len() as u32 - 1) as usize);
            if lane.target(defs, grids).is_none() {
                continue;
            }
            let mut lanes = vec![lane.at];
            for _ in 1..rng.range(def.stones.0.into(), def.stones.1.into()) {
                let aside = rng.range(0, 2 * SPREAD) as i32 - SPREAD as i32;
                let beside = u16::try_from(i32::from(lane.at) + aside);
                let free = beside.ok().filter(|at| !lanes.contains(at));
                lanes.extend(
                    free.filter(|&at| lane::Lane { at, ..lane }.target(defs, grids).is_some()),
                );
            }
            return Some(Shower {
                grid: lane.grid,
                z: lane.z,
                way: lane.way,
                lanes,
                left: def.warn_ticks,
                seen: false,
            });
        }
        None
    })
}

/// The sensors see `shower` coming, the better the watch the sooner.
fn look_out(world: &mut World, grids: &Grids, shower: &mut Shower) {
    let all = world.resource::<Defs>().threats.meteoroids.warn_ticks;
    if shower.seen || shower.left > sees_stones(world, grids, SectorId::HOME, all) {
        return;
    }
    shower.seen = true;
    let at = targets(world.resource::<Defs>(), grids, shower);
    news::meteoroids_seen(world, grids, at, shower.left);
}

/// What the stones of `shower` will hit, as things are now.
pub(crate) fn targets(defs: &Defs, grids: &Grids, shower: &Shower) -> Vec<Position> {
    let lanes = shower.lanes.iter().map(|&at| lane::Lane {
        grid: shower.grid,
        z: shower.z,
        way: shower.way,
        at,
    });
    lanes.filter_map(|l| l.target(defs, grids)).collect()
}

/// They are here. One with something else in its way by now is lost.
fn hit(world: &mut World, grids: &mut Grids, shower: &Shower) {
    let at = targets(world.resource::<Defs>(), grids, shower);
    if at.is_empty() {
        return;
    }
    news::meteoroids_hit(world, grids, &at);
    let (least, most) = world.resource::<Defs>().threats.meteoroids.damage;
    for at in at {
        let damage = world.resource_mut::<SimRng>().range(least, most);
        lane::streak(world, grids, at, shower.way);
        let _ = hit_tile(world, grids, at, Attack::new(damage, DamageKind::Brute));
    }
}

/// The stones the player knows of.
pub(crate) fn expected(world: &World) -> Option<&Shower> {
    let coming = world.get_resource::<Meteoroids>()?.coming.as_ref();
    coming.filter(|s| s.seen)
}
