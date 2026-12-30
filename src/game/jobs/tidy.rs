//! Tidying: loose items on the player's grids carried to stockpiles
//! ([`JobKind::HaulToStockpile`]), the last of jobs. Listed only for crew
//! left free once every other job is handed out ([`tidy_jobs`]), and only
//! a few stacks looked at a tick, so a tidy station costs little.
//!
//! A stack goes when it lies loose, or in a unit things only wait in (an
//! ore bin: `passes_on` in `tiles.ron`) and not in any other, on one of the
//! player's grids, claimed by nobody and named by no job, not burning,
//! not marked to be left alone ([`LeftAlone`]),
//! not hung on an IV stand, and not on a stockpile tile that takes it. Where it goes is
//! [`Stockpiles::target`]. The hauler claims what they lift
//! ([`STOCKPILE_OWNER`]), so nobody else goes for it, and anyone may
//! still take it from them. Put down where it was going, it is nobody's.
//! A delivery that fails (the unit filled up meanwhile) puts it down where
//! the hauler stands, to be tidied again.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::{abort, by_id, JobAssignment, JobKind, JobStage, STOCKPILE_OWNER};
use bevy_ecs::world::EntityRef;

use crate::game::equipment::carried::{contents, find_by_id};
use crate::game::equipment::StorageUnit;
use crate::game::fast_hash::FastSet;
use crate::game::fire::Burning;
use crate::game::grid::Grids;
use crate::game::left_alone::LeftAlone;
use crate::game::pawn_orders::PawnOrder;
use crate::game::read;
use crate::game::reservations::ReservedFor;
use crate::game::schedule::TickCount;
use crate::game::spacewalk::{can_stay, is_outside};
use crate::game::storage::stockpile::{KnownPiles, Stockpiles};
use crate::game::storage::{unit_at, unit_def};
use crate::game::world::{Item, PersistId, Position};
use crate::game::Defs;

/// How many loose stacks are looked at a tick, at most: each look is a
/// search for where it goes. Which come first turns with the tick, so a
/// stack nobody can reach never keeps the rest waiting.
pub const TIDY_LOOKS: usize = 8;

/// The stacks that could be tidied, by `PersistId`: `(entity, where)`.
pub(crate) fn untidy(world: &World, grids: &Grids) -> Vec<(Entity, Position)> {
    let defs = world.resource::<Defs>();
    let loose = read::with_both::<Item, Position>(world).map(|(e, item, &at)| (e, item, at));
    let mut found: Vec<(u64, Entity, Position)> = loose
        .chain(waiting(world))
        .filter_map(|(e, item, at)| {
            let grid = grids.get(at.grid).filter(|g| g.owner.is_player())?;
            let filter = grid.level(at.z)?.stockpiles.get(&at.xy());
            let kept = filter.is_some_and(|&f| defs.stockpile_takes(f, item.item_type_id));
            let taken =
                e.contains::<ReservedFor>() || e.contains::<Burning>() || e.contains::<LeftAlone>();
            let hung = || crate::game::medical::iv::is_stand(grids, at);
            (!kept && !taken && !hung()).then_some((e.get::<PersistId>()?.0, e.id(), at))
        })
        .collect();
    // Nearly always, all is in its place.
    if found.is_empty() {
        return Vec::new();
    }
    let named: FastSet<u64> = read::with::<JobAssignment>(world)
        .filter_map(|(_, a)| a.job.fetches().map(|(_, item)| item))
        .collect();
    found.retain(|(id, ..)| !named.contains(id));
    found.sort_unstable_by_key(|&(id, ..)| id);
    found.into_iter().map(|(_, e, at)| (e, at)).collect()
}

/// What is in the units things only wait in, and where.
fn waiting(world: &World) -> impl Iterator<Item = (EntityRef<'_>, &Item, Position)> {
    let units = read::with_both::<StorageUnit, Position>(world);
    let bins = units.filter(move |(e, ..)| {
        let holds = unit_def(world, e.id()).and_then(|d| d.storage.as_ref());
        holds.is_some_and(|h| h.passes_on)
    });
    bins.flat_map(move |(e, _, &at)| {
        let held = contents(world, e.id()).iter();
        held.filter_map(move |&item| {
            let e = world.get_entity(item)?;
            Some((e, e.get::<Item>()?, at))
        })
    })
}

/// The stockpiles as they are now, with what crew are bringing to them.
pub(super) fn surveyed(world: &World, grids: &Grids) -> Stockpiles {
    let mut piles = Stockpiles::survey(world, grids);
    for (_, job) in read::with::<JobAssignment>(world) {
        if let JobKind::HaulToStockpile {
            item,
            count,
            target,
            ..
        } = job.job
        {
            if let Some(item) = by_id(world, item) {
                piles.bring(world, item, target, count);
            }
        }
    }
    piles
}

/// Tidy jobs for at most `wanted` haulers, from at most [`TIDY_LOOKS`]
/// stacks, those taken by other jobs left alone. Empty without
/// stockpiles. `piles` are the stockpiles as they are now ([`surveyed`]),
/// if someone looked already. What is learned of the ways to them is kept in
/// the world for the next tick ([`KnownPiles`]).
pub(crate) fn tidy_jobs(
    world: &mut World,
    grids: &Grids,
    wanted: usize,
    piles: Option<Stockpiles>,
) -> Vec<JobKind> {
    let any = grids
        .iter()
        .any(|g| g.owner.is_player() && g.levels.iter().any(|(_, l)| !l.stockpiles.is_empty()));
    if !any || wanted == 0 {
        return Vec::new();
    }
    let mut stacks = untidy(world, grids);
    stacks.retain(|&(_, at)| !is_outside(grids, at));
    if stacks.is_empty() {
        return Vec::new();
    }
    let mut known = world.remove_resource::<KnownPiles>().unwrap_or_default();
    let piles = piles.unwrap_or_else(|| surveyed(world, grids));
    let jobs = jobs_for(world, grids, wanted, (&stacks, piles), &mut known);
    world.insert_resource(known);
    jobs
}

/// The jobs of [`tidy_jobs`] for the `stacks` whose turn it is.
fn jobs_for(
    world: &World,
    grids: &Grids,
    wanted: usize,
    (stacks, mut piles): (&[(Entity, Position)], Stockpiles),
    known: &mut KnownPiles,
) -> Vec<JobKind> {
    piles.refresh(grids, known);
    let turn = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    let start = usize::try_from(turn).unwrap_or(0) % stacks.len().max(1);
    let looked = stacks
        .iter()
        .cycle()
        .skip(start)
        .take(stacks.len().min(TIDY_LOOKS));
    let mut jobs = Vec::new();
    for &(item, source) in looked {
        if jobs.len() == wanted {
            break;
        }
        let Some(target) = piles.target_known(world, grids, (item, source), known) else {
            continue;
        };
        let stack = world.get::<Item>(item).map_or(0, |i| i.stack_count);
        let count = Stockpiles::unit_room(world, item, target).map_or(stack, |n| n.min(stack));
        let Some(id) = world.get::<PersistId>(item).map(|p| p.0) else {
            continue;
        };
        piles.bring(world, item, target, count);
        jobs.push(JobKind::HaulToStockpile {
            item: id,
            count,
            source,
            target,
        });
    }
    jobs
}

/// Something loose out in space beside one of the player's hulls, to be
/// brought in by someone who is out there anyway.
pub(super) fn from_outside(world: &World, grids: &Grids) -> Option<JobKind> {
    let mut stacks = untidy(world, grids);
    stacks.retain(|&(_, at)| can_stay(grids, world.resource(), at));
    if stacks.is_empty() {
        return None;
    }
    let piles = surveyed(world, grids);
    stacks.into_iter().find_map(|(item, source)| {
        let target = piles.target(world, grids, item, source)?;
        let count = world.get::<Item>(item)?.stack_count;
        let count = Stockpiles::unit_room(world, item, target).map_or(count, |n| n.min(count));
        Some(JobKind::HaulToStockpile {
            item: world.get::<PersistId>(item)?.0,
            count,
            source,
            target,
        })
    })
}

/// The pawn order for a tidy job's `stage`: pick the stack up while it is
/// free or theirs, then put it down at `target`.
pub(super) fn order(
    world: &World,
    who: Entity,
    (item, source, target): (u64, Position, Position),
    stage: JobStage,
) -> Option<PawnOrder> {
    let stack = by_id(world, item)?;
    if stage != JobStage::Fetch {
        return Some(PawnOrder::Drop { item, at: target });
    }
    let me = world.get::<PersistId>(who).map(|p| p.0);
    let claim = world.get::<ReservedFor>(stack);
    let free = claim.is_none_or(|c| c.owner == STOCKPILE_OWNER && c.hauler == me);
    free.then_some(PawnOrder::PickUp { item, from: source })
}

/// How many of `item` the job still wants lifted: what the unit on
/// `target` takes, or the whole stack.
pub(super) fn wanted(world: &World, item: u64, target: Position) -> u16 {
    by_id(world, item).map_or(0, |stack| {
        Stockpiles::unit_room(world, stack, target).unwrap_or(u16::MAX)
    })
}

/// `who` tried to put the stack down: done if it lies at the target or is
/// in its unit (nobody's any more); still in hand, put it down where they
/// stand instead; else the job is let go of.
pub(super) fn delivered(world: &mut World, who: Entity, assignment: JobAssignment) {
    let JobKind::HaulToStockpile {
        item,
        target,
        source,
        ..
    } = assignment.job
    else {
        return;
    };
    let stack = by_id(world, item);
    let lies = stack.and_then(|s| world.get::<Position>(s)) == Some(&target);
    let unit = unit_at(world, target);
    let stored = stack
        .zip(unit)
        .is_some_and(|(s, u)| contents(world, u).contains(&s));
    if let (Some(stack), true) = (stack, lies || stored) {
        crate::game::activity::other::stored(world, who, stack, Some(source));
        world.entity_mut(stack).remove::<ReservedFor>();
        world.entity_mut(who).remove::<JobAssignment>();
        return;
    }
    let here = world.get::<Position>(who).copied();
    let held = find_by_id(world, who, item).is_some();
    match here.filter(|&h| held && h != target) {
        Some(here) => {
            let JobKind::HaulToStockpile { count, source, .. } = assignment.job else {
                return;
            };
            let job = JobKind::HaulToStockpile {
                item,
                count,
                source,
                target: here,
            };
            world.entity_mut(who).insert(JobAssignment {
                job,
                stage: JobStage::Deliver,
                acted: false,
            });
        }
        None => abort(world, who),
    }
}
