//! Looking after someone, a tick at a time: bringing what helps and using
//! it, dragging the collapsed to a bed, and lying in one.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::super::board::SUPPLY_LOOK_TICKS;
use super::super::{abort, JobAssignment, JobKind, JobStage};
use super::apply::{apply, operate_step, Used};
use super::assign::{give, is_worth_waiting};
use super::places::{better, stand_by, will_do_here};
use super::supplies::{supply, Supply};
use super::{wants, Remedy};
use crate::game::defs::Defs;
use crate::game::equipment::outside::in_reach;
use crate::game::grid::Grids;
use crate::game::medical::{is_downed, is_lying, lying_on, rest, Treating};
use crate::game::pawn_orders::{beside, can_stand, shortest_path};
use crate::game::persist_index::by_id;
use crate::game::pull::{self, Pulling};
use crate::game::schedule::TickCount;
use crate::game::spacing::is_taken;
use crate::game::world::{Path, Position};

/// How getting somewhere goes.
#[derive(PartialEq, Eq)]
pub(crate) enum Walk {
    There,
    Going,
    NoWay,
}

/// Have `who` walk to the nearest of `goals`.
pub(crate) fn walk(world: &mut World, grids: &Grids, who: Entity, goals: &[Position]) -> Walk {
    walk_as(world, grids, who, goals, false)
}

/// [`walk`], going `out` into space too for someone in a suit.
pub(crate) fn walk_as(
    world: &mut World,
    grids: &Grids,
    who: Entity,
    goals: &[Position],
    out: bool,
) -> Walk {
    let Some(&here) = world.get::<Position>(who) else {
        return Walk::NoWay;
    };
    if goals.contains(&here) {
        if let Some(mut path) = world.get_mut::<Path>(who) {
            path.0.clear();
        }
        return Walk::There;
    }
    let end = world.get::<Path>(who).and_then(|p| p.0.last().copied());
    if end.is_some_and(|end| goals.contains(&end)) {
        return Walk::Going;
    }
    let way = shortest_path(
        world.resource::<Defs>(),
        grids,
        here,
        goals.iter().copied(),
        out,
    );
    match way {
        Some(way) => {
            world.entity_mut(who).insert(Path(way));
            Walk::Going
        }
        None => Walk::NoWay,
    }
}

/// Have `who` walk up to `at`: where nobody stands, if there is such a side.
fn walk_beside(world: &mut World, grids: &Grids, who: Entity, at: Position) -> Walk {
    let defs = world.resource::<Defs>();
    let sides = beside(at).map(|(side, _)| side);
    let sides: Vec<Position> = sides.filter(|&s| can_stand(defs, grids, s)).collect();
    let mut open = sides.clone();
    open.retain(|&s| !is_taken(world, who, s));
    walk(
        world,
        grids,
        who,
        if open.is_empty() { &sides } else { &open },
    )
}

/// Have `who` walk to where they can treat `patient`, who lies at `at`:
/// beside them, and in reach of the stand their blood hangs on.
fn walk_to_treat(world: &mut World, grids: &Grids, who: Entity, at: Position, w: Remedy) -> Walk {
    let stand = stand_by(grids, at).filter(|_| w == Remedy::Transfuse);
    let Some(stand) = stand else {
        return walk_beside(world, grids, who, at);
    };
    let near = |p: Position| p.x.abs_diff(stand.x) <= 1 && p.y.abs_diff(stand.y) <= 1;
    let defs = world.resource::<Defs>();
    let sides = beside(at).map(|(side, _)| side);
    let sides: Vec<Position> = sides
        .filter(|&s| near(s) && can_stand(defs, grids, s))
        .collect();
    walk(world, grids, who, &sides)
}

/// A tick of `who` looking after the patient `id` with what they have on
/// them: walk up, use it, fetch the next thing, until there is nothing left
/// they can do here.
pub(in crate::game::jobs) fn tend(world: &mut World, grids: &Grids, who: Entity, id: u64) {
    if world.get::<Treating>(who).is_some() {
        return;
    }
    let patient = by_id(world, id);
    let at = patient.and_then(|p| world.get::<Position>(p).copied());
    let (Some(patient), Some(at)) = (patient, at) else {
        return abort(world, who);
    };
    let myself = patient == who;
    if !myself && !is_lying(world, patient) {
        return abort(world, who); // up and about
    }
    let wants = wants(world, patient);
    if take_step(world, grids, who, patient, &wants) {
        return;
    }
    let mut able = wants
        .into_iter()
        .filter(|&w| myself || will_do_here(world, grids, patient, w));
    let next = able.find_map(|w| Some((w, supply(world, grids, who, patient, w)?)));
    let Some((remedy, supply)) = next else {
        return abort(world, who);
    };
    // Better done in a bed: they are taken there first, or go.
    if !myself && !remedy.is_urgent() && better(world, grids, patient, remedy).is_some() {
        return abort(world, who);
    }
    if let Supply::Fetch(load) = supply {
        return give(world, who, JobKind::Treat { patient: id, load });
    }
    if !myself {
        match walk_to_treat(world, grids, who, at, remedy) {
            Walk::There => {}
            Walk::Going => return,
            Walk::NoWay => return abort(world, who),
        }
    }
    match apply(world, grids, who, patient, remedy) {
        Used::Yes => {}
        Used::Step => set_stage(world, who, JobStage::Work),
        Used::No => abort(world, who),
    }
}

fn set_stage(world: &mut World, who: Entity, stage: JobStage) {
    if let Some(mut job) = world.get_mut::<JobAssignment>(who) {
        job.stage = stage;
    }
}

/// When the time a step of an operation takes is up, take it.
fn take_step(
    world: &mut World,
    grids: &Grids,
    who: Entity,
    patient: Entity,
    wants: &[Remedy],
) -> bool {
    let job = world.get::<JobAssignment>(who);
    if job.is_none_or(|j| j.stage != JobStage::Work) {
        return false;
    }
    set_stage(world, who, JobStage::Deliver);
    let mut operations = wants.iter().filter(|w| matches!(w, Remedy::Operate(..)));
    let next = operations.find(|&&w| supply(world, grids, who, patient, w) == Some(Supply::Ready));
    next.is_some_and(|&w| operate_step(world, grids, who, patient, w))
}

/// A tick of `who` dragging the patient `id` to `bed`: take hold, walk onto
/// the bed and off it on another side, which leaves them lying in it.
pub(in crate::game::jobs) fn carry(
    world: &mut World,
    grids: &Grids,
    who: Entity,
    id: u64,
    bed: Position,
) {
    let patient = by_id(world, id);
    let at = patient.and_then(|p| world.get::<Position>(p).copied());
    let (Some(patient), Some(at), Some(&here)) = (patient, at, world.get::<Position>(who)) else {
        return abort(world, who);
    };
    let taken = lying_on(world, bed).is_some_and(|other| other != patient);
    if at == bed || taken || !is_downed(world, patient) {
        return abort(world, who);
    }
    if world.get::<Pulling>(who) != Some(&Pulling(id)) {
        if in_reach(world, who, &at) && at != here {
            if !pull::set(world, who, Some(id)) {
                abort(world, who);
            }
            return;
        }
        if walk_beside(world, grids, who, at) == Walk::NoWay {
            abort(world, who);
        }
        return;
    }
    let goals = if here == bed {
        let defs = world.resource::<Defs>();
        let off = beside(bed).map(|(side, _)| side);
        off.filter(|&s| s != at && can_stand(defs, grids, s))
            .collect()
    } else {
        vec![bed]
    };
    if walk(world, grids, who, &goals) == Walk::NoWay {
        abort(world, who);
    }
}

/// A tick of `who` going to lie in `bed` and lying there for as long as
/// there is help to come.
pub(in crate::game::jobs) fn lie(world: &mut World, grids: &Grids, who: Entity, bed: Position) {
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    let looks = tick.is_multiple_of(SUPPLY_LOOK_TICKS);
    if looks && !is_worth_waiting(world, grids, who) {
        abort(world, who);
        return;
    }
    if lying_on(world, bed).is_some_and(|other| other != who) {
        abort(world, who);
        return;
    }
    if is_lying(world, who) {
        return;
    }
    match walk(world, grids, who, &[bed]) {
        Walk::There => rest(world, who, true),
        Walk::Going => {}
        Walk::NoWay => abort(world, who),
    }
}
