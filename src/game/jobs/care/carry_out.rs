//! Looking after someone, a tick at a time: bringing what helps and using
//! it, dragging the collapsed to a bed, and lying in one.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::super::board::SUPPLY_LOOK_TICKS;
use super::super::{abort, JobAssignment, Load};
use super::assign::is_worth_waiting;
use super::{fits, wants, Remedy};
use crate::game::defs::Defs;
use crate::game::equipment::carried;
use crate::game::equipment::outside::in_reach;
use crate::game::grid::Grids;
use crate::game::medical::{is_downed, is_lying, lying_on, rest, treatment};
use crate::game::medical::{Body, BodyPart, DamageKind, Treating};
use crate::game::pawn_orders::{beside, can_stand, shortest_path};
use crate::game::persist_index::by_id;
use crate::game::pull::{self, Pulling};
use crate::game::schedule::TickCount;
use crate::game::spacing::is_taken;
use crate::game::world::{Item, Path, Position};

/// The job is over.
fn done(world: &mut World, who: Entity) {
    world.entity_mut(who).remove::<JobAssignment>();
}

/// How getting somewhere goes.
#[derive(PartialEq, Eq)]
enum Walk {
    There,
    Going,
    NoWay,
}

/// Have `who` walk to the nearest of `goals`.
fn walk(world: &mut World, grids: &Grids, who: Entity, goals: &[Position]) -> Walk {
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
    let way = shortest_path(world.resource::<Defs>(), grids, here, goals.iter().copied());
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

/// The part of `patient` an item for `remedy` goes on: the worst.
fn worst_part(world: &World, patient: Entity, remedy: Remedy) -> BodyPart {
    let Some(body) = world.get::<Body>(patient) else {
        return BodyPart::Chest;
    };
    let need = |&p: &BodyPart| match remedy {
        Remedy::StopBleeding => body.bleeding[p.index()],
        Remedy::Dress(DamageKind::Brute) => body.part(p).brute,
        Remedy::Dress(_) => body.part(p).burn,
        _ => 0,
    };
    BodyPart::ALL
        .into_iter()
        .max_by_key(need)
        .unwrap_or_default()
}

/// A tick of `who` with what `load` names in hand for the patient `id`:
/// walk up, use it, and again while there is some left that helps.
pub(in crate::game::jobs) fn tend(
    world: &mut World,
    grids: &Grids,
    who: Entity,
    id: u64,
    load: Load,
) {
    if world.get::<Treating>(who).is_some() {
        return;
    }
    let stack = carried::find_by_id(world, who, load.item).map(|c| c.item);
    let kind = stack.and_then(|s| Some(world.get::<Item>(s)?.item_type_id));
    let (Some(kind), Some(patient)) = (kind, by_id(world, id)) else {
        done(world, who);
        return;
    };
    let myself = patient == who;
    let defs = world.resource::<Defs>();
    let mut wanted = wants(world, patient).into_iter();
    let remedy = wanted.find(|&w| fits(defs, w, kind));
    let at = world.get::<Position>(patient).copied();
    // Better already, or up and about.
    let (Some(remedy), Some(at), true) = (remedy, at, myself || is_lying(world, patient)) else {
        abort(world, who);
        return;
    };
    if !myself {
        match walk_beside(world, grids, who, at) {
            Walk::There => {}
            Walk::Going => return,
            Walk::NoWay => return abort(world, who),
        }
    }
    let part = worst_part(world, patient, remedy);
    let to = (!myself).then_some(id);
    if treatment::start(world, who, load.item, part, to).is_err() {
        abort(world, who);
    }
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
