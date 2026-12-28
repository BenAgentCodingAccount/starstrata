//! Where the hurt are looked after: an operating table for surgery, a bed
//! beside an IV stand for blood, else any medical bed, else a bunk.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::super::{JobAssignment, JobKind};
use super::{our_crew, Remedy};
use crate::game::defs::Defs;
use crate::game::grid::Grids;
use crate::game::medical::surgery::open_on;
use crate::game::medical::{is_downed, iv, lying_on, IvLine};
use crate::game::pathfinding::{find_nearest_across, MAX_SEARCH_NODES};
use crate::game::pawn_orders::{beside, can_stand};
use crate::game::workplace::level_of;
use crate::game::world::{Position, TileKind};

/// A kind of place to lie, and whether it must be beside an IV stand.
type Place = (TileKind, bool);

/// The places for `remedy`, best first.
fn places(remedy: Remedy) -> &'static [Place] {
    use TileKind::{Bunk, MedicalBed, OperatingTable};
    match remedy {
        // What can wait is done on a table or a medical bed, or not at all.
        Remedy::Ordered(..) => &[(OperatingTable, false), (MedicalBed, false)],
        Remedy::Operate(..) => &[(OperatingTable, false), (MedicalBed, false), (Bunk, false)],
        Remedy::Transfuse => &[(MedicalBed, true), (Bunk, true)],
        _ => &[(MedicalBed, false), (Bunk, false)],
    }
}

/// An IV stand beside `at`, the first in reading order.
pub(super) fn stand_by(grids: &Grids, at: Position) -> Option<Position> {
    let mut sides: Vec<Position> = beside(at).map(|(side, _)| side).collect();
    sides.sort_unstable_by_key(|p| (p.y, p.x));
    sides.into_iter().find(|&p| iv::is_stand(grids, p))
}

fn is_a(grids: &Grids, at: Position, (kind, stand): Place) -> bool {
    let tile = level_of(grids, at).and_then(|l| l.tile_map.tile(at.x, at.y));
    tile == Some(kind) && (!stand || stand_by(grids, at).is_some())
}

/// Whether nobody lies at `at`, or is on the way to, but `patient`.
fn is_free(world: &World, at: Position, patient: Entity) -> bool {
    let meant = |who: Entity| {
        let job = world.get::<JobAssignment>(who).map(|a| a.job);
        matches!(job, Some(JobKind::LieDown { bed } | JobKind::CarryToBed { bed, .. }) if bed == at)
    };
    lying_on(world, at).is_none()
        && !our_crew(world)
            .into_iter()
            .any(|who| who != patient && meant(who))
}

/// A better place to give `patient` `remedy` than where they are, the
/// nearest of the best kind that is free. None in the middle of an
/// operation or a drip.
///
/// The collapsed are dragged there, so for them it is on their grid, with a
/// way off it on two sides, for the one who pulls goes over it.
pub(super) fn better(
    world: &World,
    grids: &Grids,
    patient: Entity,
    remedy: Remedy,
) -> Option<Position> {
    let here = *world.get::<Position>(patient)?;
    if open_on(world, patient).is_some() || world.get::<IvLine>(patient).is_some() {
        return None;
    }
    let defs = world.resource::<Defs>();
    let dragged = is_downed(world, patient);
    let will_do = |at: Position| {
        let sides = beside(at).filter(|&(side, _)| can_stand(defs, grids, side));
        !dragged || (at.grid == here.grid && sides.count() >= 2)
    };
    let all = places(remedy).iter();
    let better_ones = all.take_while(|&&place| !is_a(grids, here, place));
    for &place in better_ones {
        let goal = |at| is_a(grids, at, place) && is_free(world, at, patient) && will_do(at);
        if let Some(way) = find_nearest_across(grids, defs, here, MAX_SEARCH_NODES, goal) {
            return Some(way.last().copied().unwrap_or(here));
        }
    }
    None
}

/// Whether `remedy` can be given to `patient` where they lie.
pub(super) fn will_do_here(world: &World, grids: &Grids, patient: Entity, remedy: Remedy) -> bool {
    let at = world.get::<Position>(patient);
    match remedy {
        Remedy::Transfuse => at.is_some_and(|&at| stand_by(grids, at).is_some()),
        Remedy::Ordered(..) => {
            let mut all = places(remedy).iter();
            at.is_some_and(|&at| all.any(|&place| is_a(grids, at, place)))
        }
        _ => true,
    }
}
