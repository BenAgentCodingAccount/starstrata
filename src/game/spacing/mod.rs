//! Keeping people off one another's tiles.
//!
//! People may walk through each other, but nobody the player does not
//! possess *stays* on a tile someone else stands on. [`spacing_system`]
//! runs between the combat AI and crew planning:
//!
//! - **Two who stopped on one tile:** one goes to the nearest free tile
//!   ([`free_place`]), before their orders, job and routine. Air that hurts
//!   and an enemy in sight come first; so does treating someone.
//! - **Three or more ([`CROWD`]):** all but one go, whatever else they do.
//! - **Someone about to stop on a taken tile** stops at a free one, and
//!   someone whose way leads over a person standing still goes round them
//!   when that costs little ([`way`]).
//! - **Two walking the same way as one:** one falls a step behind.
//!
//! Who stays ([`Standing::rank`]): the possessed, then those busy with
//! something on the spot, then the lowest `PersistId`. The downed and the
//! lying take up no room.

mod places;
mod way;

pub(crate) use places::while_nobody_moves;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::ai::Engaged;
use crate::game::defs::Defs;
use crate::game::engine::PossessedActor;
use crate::game::grid::Grids;
use crate::game::jobs::JobAssignment;
use crate::game::medical::hazard::is_hazard_tile;
use crate::game::medical::{is_downed, lying::is_lying, Treating};
use crate::game::pawn_orders::OrderQueue;
use crate::game::people::people;
use crate::game::schedule::with_grids;
use crate::game::systems::flee::{is_door, wait_to_search};
use crate::game::world::{
    MoveSpeed, Path, PersistId, Piloting, Position, Routine, StepCooldown, WorkingOn,
};

/// This many on one tile is too many, whatever they are doing.
pub const CROWD: usize = 3;

/// Someone stepping off a shared tile this tick: `crew_plan_system` leaves
/// them to it. Set anew each tick before anyone reads it, so never saved.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct MakingRoom;

/// Someone on their feet, as spacing sees them.
#[derive(Debug, Clone, Copy)]
struct Standing {
    who: Entity,
    id: u64,
    at: Position,
    /// Where their path takes them next, if they walk.
    next: Option<Position>,
    possessed: bool,
    /// Giving or getting treatment.
    treating: bool,
    /// At a helm or a building site, or with an order or a job.
    busy: bool,
    /// With an order or a job whose commands are still to come: they get a
    /// tick to give them (to pick something up right here, say).
    about_to_act: bool,
}

impl Standing {
    /// Who of several on a tile stays: the lowest.
    fn rank(&self) -> (bool, bool, bool, u64) {
        (!self.possessed, !self.treating, !self.busy, self.id)
    }

    /// Whether they stay where they are for now.
    fn settled(&self) -> bool {
        self.possessed || self.next.is_none()
    }
}

/// Everyone on their feet, by `PersistId`.
fn standing(world: &World) -> Vec<Standing> {
    let possessed = world.get_resource::<PossessedActor>().and_then(|p| p.0);
    let patients: Vec<u64> = crate::game::read::with::<Treating>(world)
        .map(|(_, t)| t.patient)
        .collect();
    let mut found: Vec<Standing> = people(world)
        .filter(|e| !is_downed(world, e.id()) && !is_lying(world, e.id()))
        .filter_map(|e| {
            let id = e.get::<PersistId>()?.0;
            Some(Standing {
                who: e.id(),
                id,
                at: *e.get::<Position>()?,
                next: e.get::<Path>().and_then(|p| p.0.first().copied()),
                possessed: possessed == Some(e.id()),
                treating: e.contains::<Treating>()
                    || e.contains::<crate::game::looting::Looting>()
                    || patients.contains(&id),
                busy: e.contains::<WorkingOn>()
                    || e.contains::<Piloting>()
                    || e.contains::<OrderQueue>()
                    || e.contains::<JobAssignment>(),
                about_to_act: e.get::<OrderQueue>().is_some_and(|q| !q.acted)
                    || e.get::<JobAssignment>().is_some_and(|j| !j.acted),
            })
        })
        .collect();
    found.sort_unstable_by_key(|s| s.id);
    found
}

/// Whether someone other than `who` stays on `at`: standing there, going
/// nowhere.
pub fn is_taken(world: &World, who: Entity, at: Position) -> bool {
    let possessed = world.get_resource::<PossessedActor>().and_then(|p| p.0);
    let stays = |e: Entity| {
        e != who
            && (possessed == Some(e) || world.get::<Path>(e).is_none_or(|p| p.0.is_empty()))
            && !is_downed(world, e)
            && !is_lying(world, e)
    };
    if let Some(places) = world.get_resource::<places::Places>() {
        return places.at(world, at).iter().any(|&e| stays(e));
    }
    people(world).any(|e| e.get::<Position>() == Some(&at) && stays(e.id()))
}

/// Who made room last tick, and whether any two people share a tile or one
/// is about to step onto another's: on most ticks none, and this quick look
/// is all the system costs.
fn glance(world: &World) -> (Vec<Entity>, bool) {
    let (mut last, mut at, mut next) = (Vec::new(), Vec::new(), Vec::new());
    for e in people(world) {
        if e.contains::<MakingRoom>() {
            last.push(e.id());
        }
        at.extend(e.get::<Position>().copied());
        // Only a step that is due matters.
        if e.get::<StepCooldown>().is_none_or(|c| c.0 == 0) {
            next.extend(e.get::<Path>().and_then(|p| p.0.first().copied()));
        }
    }
    at.sort_unstable();
    let shared = at.windows(2).any(|two| two[0] == two[1]);
    let close = shared || next.iter().any(|n| at.binary_search(n).is_ok());
    (last, close)
}

/// Spacing system: see the module docs.
pub fn spacing_system(world: &mut World) {
    let (last, close) = glance(world);
    for who in last {
        world.entity_mut(who).remove::<MakingRoom>();
    }
    if !close {
        return;
    }
    let all = standing(world);
    let mut tiles: BTreeMap<Position, Vec<Standing>> = BTreeMap::new();
    for s in &all {
        tiles.entry(s.at).or_default().push(*s);
    }
    // Where people stay, or are going to: nobody else picks one of these.
    let mut kept: Vec<Position> = all.iter().filter(|s| s.settled()).map(|s| s.at).collect();
    let ends = all.iter().filter_map(|s| {
        let path = world.get::<Path>(s.who)?;
        path.0.last().copied()
    });
    kept.extend(ends);
    with_grids(world, |world, grids| {
        for on in tiles.values_mut().filter(|on| on.len() > 1) {
            on.sort_unstable_by_key(Standing::rank);
            clear_tile(world, grids, on, &mut kept);
        }
        for s in all.iter().filter(|s| !s.possessed) {
            if world.get::<MakingRoom>(s.who).is_none() {
                way::mind_the_way(world, grids, s, &tiles, &mut kept);
            }
        }
    });
}

/// Send off those of `on`, one tile's people with the one who stays first,
/// who should go now.
fn clear_tile(world: &mut World, grids: &Grids, on: &[Standing], kept: &mut Vec<Position>) {
    let crowd = on.len() >= CROWD;
    // Walkers are leaving anyway: whoever stopped first in rank stays.
    let stays = on.iter().find(|s| s.settled()).map(|s| s.who);
    for s in on {
        if s.possessed || !s.settled() || stays == Some(s.who) {
            continue;
        }
        let threat = || {
            is_hazard_tile(world, grids, s.who, s.at)
                || world.get::<Engaged>(s.who).is_some_and(|e| e.foe_seen)
        };
        if !crowd && (s.treating || s.about_to_act || threat()) {
            continue;
        }
        let Some(way) = free_place(world, grids, s.who, s.at, kept, crowd) else {
            continue;
        };
        let Some(&end) = way.last() else { continue };
        kept.push(end);
        world
            .entity_mut(s.who)
            .remove::<(WorkingOn, Piloting)>()
            .insert((Path(way), MakingRoom));
    }
}

/// The way from `from` to the nearest tile to stay on: no door, nobody
/// staying on it or heading for it (`kept`), and air that does `who` no
/// harm unless `desperate`. Empty when `from` is one.
fn free_place(
    world: &World,
    grids: &Grids,
    who: Entity,
    from: Position,
    kept: &[Position],
    desperate: bool,
) -> Option<Vec<Position>> {
    /// How many places it looks at: a room's worth.
    const NODES: usize = 200;
    let defs = world.resource::<Defs>();
    let free = |p: Position| !is_door(grids, defs, p) && !kept.contains(&p);
    let search = |goal: &dyn Fn(Position) -> bool| {
        crate::game::pathfinding::find_nearest_across(grids, defs, from, NODES, goal)
    };
    let safe = |p: Position| free(p) && !is_hazard_tile(world, grids, who, p);
    search(&safe).or_else(|| desperate.then(|| search(&free)).flatten())
}
