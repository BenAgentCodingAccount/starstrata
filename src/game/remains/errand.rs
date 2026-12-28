//! Seeing to a body, a tick at a time ([`step`]), for a job as for an order:
//! getting it ready where that is asked for, dragging it to where it goes,
//! and putting it there. How far it is is kept on the body ([`Remains`]), so
//! someone else can go on with it.
//!
//! The crew's own are prepared for their drawer near it, on the best place
//! there is ([`places::prepare_at`]); others are stripped of everything
//! where they lie. What comes off lies there for the next who tidies.
//!
//! [`Remains`]: super::Remains

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::holder::{self, tick};
use super::places::{self, id_of};
use super::{def, flung, is_dead, is_own, note, remains, Deed};
use crate::game::activity::{did, Topic};
use crate::game::defs::Defs;
use crate::game::equipment::outside::in_reach;
use crate::game::equipment::{EquipSlot, Equipment};
use crate::game::grid::Grids;
use crate::game::heading::Heading;
use crate::game::jobs::care::{walk_as, Walk};
use crate::game::jobs::{JobAssignment, JobKind};
use crate::game::looting::undress;
use crate::game::names::full_name;
use crate::game::pawn_orders::{beside, can_stand, OrderQueue, PawnOrder};
use crate::game::persist_index::by_id;
use crate::game::pull::{self, Pulling};
use crate::game::skills::{rate, Work};
use crate::game::spacewalk;
use crate::game::world::Position;

/// How an errand goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Went {
    On,
    Done,
    /// It can't be done as things are.
    No,
}

/// Where the body goes in the end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Goal {
    /// Into the machine at the first, from the second.
    Into(Position, Position),
    Tile(Position),
    /// Thrown from there.
    Over(Position, Heading),
}

/// Someone, the body they see to, and where both are.
#[derive(Clone, Copy)]
struct Pair {
    who: Entity,
    body: Entity,
    id: u64,
    at: Position,
}

/// A tick of `who` doing `deed` with the body `id`. They hold on to nothing
/// once it is over.
pub(crate) fn step(world: &mut World, grids: &Grids, who: Entity, id: u64, deed: Deed) -> Went {
    let went = go_on(world, grids, who, id, deed);
    if went == Went::On {
        return went;
    }
    world.entity_mut(who).remove::<Pulling>();
    let Some(body) = by_id(world, id).filter(|&b| is_dead(world, b)) else {
        return went;
    };
    let again = tick(world) + u64::from(def(world).again_after);
    note(world, body, |r| {
        (r.to, r.place) = (None, None);
        match went {
            Went::Done if deed != Deed::Morgue => r.fate = None,
            Went::Done => {}
            _ => r.again = again,
        }
    });
    went
}

/// `deed` could not be done with the body `id` now: it is left to whoever
/// is free later.
pub(crate) fn leave(world: &mut World, id: u64, deed: Deed) {
    let body = by_id(world, id).filter(|&b| world.get::<Position>(b).is_some());
    if let Some(body) = body.filter(|&b| is_dead(world, b)) {
        note(world, body, |r| r.fate = Some(deed));
    }
}

fn go_on(world: &mut World, grids: &Grids, who: Entity, id: u64, deed: Deed) -> Went {
    let body = by_id(world, id).filter(|&b| is_dead(world, b));
    let at = body.and_then(|b| world.get::<Position>(b).copied());
    let (Some(body), Some(at)) = (body, at) else {
        return Went::No;
    };
    let pair = Pair { who, body, id, at };
    if deed == Deed::Strip {
        return strip(world, grids, pair).unwrap_or(Went::Done);
    }
    let Some(goal) = goal(world, grids, pair, deed) else {
        return Went::No;
    };
    let own = is_own(world, body);
    let ready = match (deed, goal) {
        (Deed::Morgue, Goal::Into(_, front)) if own => prepare(world, grids, pair, front),
        (Deed::Morgue, Goal::Into(..))
        | (Deed::Space { strip: true } | Deed::Burn { strip: true }, _) => {
            strip(world, grids, pair)
        }
        _ => None,
    };
    if let Some(went) = ready {
        return went;
    }
    match goal {
        Goal::Tile(to) => lay(world, grids, pair, to),
        Goal::Into(unit, front) => match drag(world, grids, pair, &[front]) {
            Went::Done if holder::put_in(world, grids, unit, body) => Went::Done,
            Went::Done => Went::No,
            other => other,
        },
        Goal::Over(from, way) => match drag(world, grids, pair, &[from]) {
            Went::Done => {
                throw(world, grids, who, body, from, way);
                Went::Done
            }
            other => other,
        },
    }
}

/// `who`, at `from`, throws `what` into space.
pub(crate) fn throw(
    world: &mut World,
    grids: &Grids,
    who: Entity,
    what: Entity,
    from: Position,
    way: Heading,
) {
    let name = match world.get::<crate::game::world::Item>(what) {
        Some(item) => {
            let defs = world.resource::<Defs>();
            format!("the {}", defs.item_name(item.item_type_id).to_lowercase())
        }
        None => full_name(world, what),
    };
    let text = format!("{} threw {name} into space", full_name(world, who));
    did(world, who, Topic::Other, text);
    flung::fling(world, grids, what, from, way);
}

/// Where the body goes: where it was going, while that will do, else the
/// best place now.
fn goal(world: &mut World, grids: &Grids, pair: Pair, deed: Deed) -> Option<Goal> {
    if let Deed::Move(to) = deed {
        return Some(Goal::Tile(to));
    }
    let kept = remains(world, pair.body).to;
    if let Some(goal) = kept.and_then(|to| still(world, grids, pair, deed, to)) {
        return Some(goal);
    }
    let kind = places::kind_for(deed)?;
    let to = places::nearest(world, grids, kind, pair.at, pair.id).or_else(|| match deed {
        Deed::Morgue => places::beside_drawers(world, grids, pair.at),
        Deed::Space { .. } if spacewalk::is_suited(world, pair.who) => {
            places::ledge(world, grids, pair.at)
        }
        _ => None,
    })?;
    note(world, pair.body, |r| (r.to, r.place) = (Some(to), None));
    still(world, grids, pair, deed, to)
}

/// What taking the body `to` that place comes to, if that will still do.
fn still(world: &World, grids: &Grids, pair: Pair, deed: Deed, to: Position) -> Option<Goal> {
    let kind = places::kind_for(deed)?;
    if let Some((found, front)) = holder::front(grids, to) {
        let takes = found == kind && places::takes(world, grids, kind, to, pair.id);
        return takes.then_some(Goal::Into(to, front));
    }
    match deed {
        Deed::Morgue => {
            let free = to == pair.at || holder::dead_at(world, to).is_empty();
            free.then_some(Goal::Tile(to))
        }
        Deed::Space { .. } => {
            let way = places::way_off(grids, world.resource(), to)?;
            Some(Goal::Over(to, way))
        }
        _ => None,
    }
}

/// Have the one who sees to the body walk to the nearest of `goals`, dressed
/// as they are.
fn go(world: &mut World, grids: &Grids, who: Entity, goals: &[Position]) -> Walk {
    let out = spacewalk::is_suited(world, who);
    walk_as(world, grids, who, goals, out)
}

/// The tiles beside `at` someone can stand on, dressed as `who` is.
fn sides(world: &World, grids: &Grids, who: Entity, at: Position) -> Vec<Position> {
    let defs = world.resource::<Defs>();
    let out = spacewalk::is_suited(world, who);
    let stands =
        |&p: &Position| can_stand(defs, grids, p) || (out && spacewalk::can_stay(grids, defs, p));
    beside(at).map(|(side, _)| side).filter(stands).collect()
}

/// Take hold of the body and walk to one of `goals` with it.
fn drag(world: &mut World, grids: &Grids, pair: Pair, goals: &[Position]) -> Went {
    let Pair { who, id, at, .. } = pair;
    if world.get::<Pulling>(who) != Some(&Pulling(id)) {
        if in_reach(world, who, &at) {
            return match pull::set(world, who, Some(id)) {
                true => Went::On,
                false => Went::No,
            };
        }
        let sides = sides(world, grids, who, at);
        return match go(world, grids, who, &sides) {
            Walk::NoWay => Went::No,
            _ => Went::On,
        };
    }
    match go(world, grids, who, goals) {
        Walk::There => Went::Done,
        Walk::Going => Went::On,
        Walk::NoWay => Went::No,
    }
}

/// Take the body to lie at `to`, from beside it.
fn lay(world: &mut World, grids: &Grids, pair: Pair, to: Position) -> Went {
    if pair.at == to {
        return Went::Done;
    }
    let mut from = sides(world, grids, pair.who, to);
    if from.is_empty() {
        from.push(to);
    }
    let went = drag(world, grids, pair, &from);
    if went == Went::Done {
        world.entity_mut(pair.body).insert(to);
        world.entity_mut(pair.who).remove::<Pulling>();
    }
    went
}

/// What the crew's own keep on; the others nothing.
fn kept(world: &World, body: Entity) -> Vec<EquipSlot> {
    match is_own(world, body) {
        true => def(world).kept.clone(),
        false => Vec::new(),
    }
}

/// The ticks it takes to get `body` ready, by hand and without skill.
fn ticks(world: &World, body: Entity, prepared: bool) -> u32 {
    if prepared {
        return def(world).prepare_ticks.max(1);
    }
    let (defs, kept) = (world.resource::<Defs>(), kept(world, body));
    let worn = world.get::<Equipment>(body);
    let worn = worn.into_iter().flat_map(|e| e.filled());
    let off = worn.filter(|(slot, _)| !kept.contains(slot));
    let ticks: u32 = off
        .map(|(slot, _)| u32::from(defs.slot(slot).strip_ticks))
        .sum();
    ticks.max(1)
}

/// Whether `body` has anything on that is to come off.
pub(crate) fn has_gear(world: &World, body: Entity) -> bool {
    let kept = kept(world, body);
    let worn = world.get::<Equipment>(body);
    worn.is_some_and(|e| e.filled().any(|(slot, _)| !kept.contains(&slot)))
}

/// Strip the body where it lies. `None` with that done.
fn strip(world: &mut World, grids: &Grids, pair: Pair) -> Option<Went> {
    if !has_gear(world, pair.body) {
        return None;
    }
    if !in_reach(world, pair.who, &pair.at) {
        let sides = sides(world, grids, pair.who, pair.at);
        return Some(match go(world, grids, pair.who, &sides) {
            Walk::NoWay => Went::No,
            _ => Went::On,
        });
    }
    // Still walking up to it: they stop here.
    let here = *world.get::<Position>(pair.who)?;
    let _ = go(world, grids, pair.who, &[here]);
    let needs = ticks(world, pair.body, false);
    if work(world, pair, needs, 100) {
        let text = |a: String, b: String| format!("{a} stripped the body of {b}");
        let text = text(full_name(world, pair.who), full_name(world, pair.body));
        did(world, pair.who, Topic::Other, text);
    }
    Some(Went::On)
}

/// Prepare one of the crew's own for the drawer whose front is `front`.
/// `None` with that done, or nowhere to do it.
fn prepare(world: &mut World, grids: &Grids, pair: Pair, front: Position) -> Option<Went> {
    let now = remains(world, pair.body);
    if now.ready {
        return None;
    }
    let place = now
        .place
        .or_else(|| places::prepare_at(world, grids, front, pair.body));
    let Some(place) = place else {
        note(world, pair.body, |r| r.ready = true);
        return None;
    };
    if now.place.is_none() {
        note(world, pair.body, |r| r.place = Some(place));
    }
    if pair.at != place {
        return Some(match lay(world, grids, pair, place) {
            Went::No => {
                // They are laid in it as they are, then.
                note(world, pair.body, |r| r.ready = true);
                Went::On
            }
            _ => Went::On,
        });
    }
    let sides = sides(world, grids, pair.who, place);
    match go(world, grids, pair.who, &sides) {
        Walk::There => {}
        Walk::Going => return Some(Went::On),
        Walk::NoWay => return Some(Went::No),
    }
    let needs = ticks(world, pair.body, true);
    let pace = rate(world, pair.who, Work::Treat).max(10);
    if work(world, pair, needs, pace) {
        note(world, pair.body, |r| r.ready = true);
        let text = |a: String, b: String| format!("{a} prepared {b} for the morgue");
        let text = text(full_name(world, pair.who), full_name(world, pair.body));
        did(world, pair.who, Topic::Other, text);
    }
    Some(Went::On)
}

/// A tick of getting the body ready, `pace` percent of one. Whether that was
/// the last of `needs`: what is to come off lies there then.
fn work(world: &mut World, pair: Pair, needs: u32, pace: u32) -> bool {
    let worked = remains(world, pair.body).worked + pace;
    let done = worked >= needs * 100;
    note(world, pair.body, |r| {
        r.worked = if done { 0 } else { worked }
    });
    if done {
        let kept = kept(world, pair.body);
        undress(world, pair.body, &kept);
    }
    done
}

/// How far `who` is with getting a body ready: the ticks left, of how many.
pub fn progress(world: &World, who: Entity) -> Option<(u16, u16)> {
    let job = world.get::<JobAssignment>(who).map(|a| a.job);
    let order = world.get::<OrderQueue>(who).and_then(|q| q.orders.front());
    let (id, deed) = match (order, job) {
        (Some(&PawnOrder::Body { body, deed, .. }), _)
        | (None, Some(JobKind::Body { body, deed, .. })) => (body, deed),
        _ => return None,
    };
    let body = by_id(world, id)?;
    let worked = remains(world, body).worked / 100;
    let of = ticks(world, body, deed == Deed::Morgue && is_own(world, body));
    let small = |v: u32| u16::try_from(v).unwrap_or(u16::MAX);
    (worked > 0).then(|| (small(of.saturating_sub(worked)), small(of)))
}

/// Whether anyone could do `deed` with `body` as things are: there is
/// somewhere for it to go, or something to take off.
pub(crate) fn can(world: &World, grids: &Grids, who: Entity, body: u64, deed: Deed) -> bool {
    let lies = by_id(world, body)
        .filter(|&b| is_dead(world, b))
        .and_then(|b| Some((b, *world.get::<Position>(b)?)));
    let Some((body, _)) = lies else {
        return false;
    };
    let id = id_of(world, body);
    let any = |kind| {
        let mut all = places::units(grids, kind).into_iter();
        all.any(|(unit, _)| places::takes(world, grids, kind, unit, id))
    };
    match deed {
        Deed::Strip => has_gear(world, body),
        Deed::Move(to) => can_stand(world.resource(), grids, to),
        Deed::Morgue => !places::units(grids, holder::Kind::Drawers).is_empty(),
        Deed::Burn { .. } => any(holder::Kind::Incinerator),
        Deed::Space { .. } => any(holder::Kind::Chute) || spacewalk::is_suited(world, who),
    }
}
