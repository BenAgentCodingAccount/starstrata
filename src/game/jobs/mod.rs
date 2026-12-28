//! Jobs nobody ordered: the job board ([`board`]) lists what needs doing on
//! the player's grids (fuel for reactors, ice for melters, crops to see to, materials to bring to blueprints,
//! sites to work on, ore to refine, parts to make, then loose items to tidy onto stockpiles
//! and, last, sensor consoles to man),
//! the dispatcher ([`dispatch`]) gives each job to the closest crew member
//! free to take it, and [`steps`] carries it out a tick at a time, through
//! the same walking and acting as pawn orders
//! ([`crate::game::pawn_orders::run`]). Materials already in someone's hands
//! go to a blueprint or a stockpile first ([`carried`]), and the hungry eat
//! before they take work ([`meals`]).
//!
//! In `crew_plan_system`, for each person in `PersistId` order: the
//! possessed and the downed lose their job; orders drop it and come first;
//! then the wait after orders; then the job; then the shift routine. Free
//! crew are given jobs at the start of the system, before anyone moves.

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::blueprint::{is_in_staging_range, Blueprint};
use crate::game::construction::ConstructionSite;
use crate::game::grid::Grids;
use crate::game::medical::hazard::{is_hazard_tile, safe_unsuited};
use crate::game::pawn_orders::{beside, can_stand, steps_to};
pub(crate) use crate::game::persist_index::by_id;
use crate::game::remains::Deed;
use crate::game::reservations::{delivered, ReservedFor};
use crate::game::world::{Path, PersistId, Position};
use crate::game::{equipment::rules, skills, spacewalk, Defs};

pub(crate) mod arms;
pub mod board;
mod bodies;
pub(crate) mod care;
mod carried;
pub mod dispatch;
mod firefight;
pub(crate) mod meals;
pub mod outside;
mod stacks;
mod steps;
pub mod tidy;

pub use care::{waiting, Waiting};
pub(crate) use steps::{mark_acted, step_done, work};

#[cfg(test)]
pub(crate) use bodies::{on_bodies, sees_to_the_dead};

#[cfg(test)]
mod tests;

/// A job on the board. Things are named by `PersistId`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobKind {
    /// Fetch `count` of `item_type` from the stack `source_item` (lying at
    /// `source`, or in a container there) and put it down at `target`, in
    /// staging range of `blueprint`.
    HaulToBlueprint {
        blueprint: u64,
        item_type: u16,
        count: u16,
        source: Position,
        source_item: u64,
        target: Position,
    },
    /// Work on the site `site` at `at` until it is done. Any site: a build,
    /// a deconstruct or a repair (a blueprint with nothing to bring becomes
    /// a site at once).
    WorkSite { site: u64, at: Position },
    /// Fetch `count` of the fuel the object `reactor` (anchored at `at`)
    /// burns from the stack `source_item` at `source`, and load it in
    /// ([`crate::game::power::fuel`]).
    RefuelReactor {
        reactor: u64,
        at: Position,
        source: Position,
        source_item: u64,
        count: u16,
    },
    /// Fetch ore as `load` says, put it into the refinery at `refinery` and
    /// work at it until it is done ([`crate::game::refining`]); with no
    /// `load`, work off what is in it.
    RefineOre {
        refinery: Position,
        load: Option<Load>,
    },
    /// Fetch what `load` says of what the fabricator at `fabricator` lacks,
    /// put it in, and once it has all work at it
    /// ([`crate::game::fabricator`]); with no `load`, work at it.
    Fabricate {
        fabricator: Position,
        load: Option<Load>,
    },
    /// Fetch what `load` says and put it into the machine at `at`, which is
    /// short of it ([`crate::game::stocking`]).
    Stock { at: Position, load: Load },
    /// Fetch one of the food `load` names and eat it, for whoever is hungry
    /// themselves ([`meals`]).
    Eat { load: Load },
    /// Work at the sensor console at `console` for a while
    /// ([`crate::game::sensors`]).
    ManSensors { console: Position },
    /// Plant, tend, pick or clear the tray at `tray`
    /// ([`crate::game::farming`]).
    Farm { tray: Position },
    /// Fetch what `load` says and treat the `patient` with it, or feed them
    /// ([`care`]).
    Treat { patient: u64, load: Load },
    /// Drag the collapsed `patient` to `bed` ([`care`]).
    CarryToBed { patient: u64, bed: Position },
    /// Do `deed` with the dead `body` lying at `at` ([`bodies`]).
    Body { body: u64, deed: Deed, at: Position },
    /// Take `item` off the dead `body` at `at`, for want of it anywhere else,
    /// and lay it down there ([`bodies`]).
    TakeOff { body: u64, item: u64, at: Position },
    /// Go and lie in `bed` to be looked after ([`care`]).
    LieDown { bed: Position },
    /// Fetch the fire extinguisher `load` names and put out what burns on the
    /// player's grids ([`firefight`]).
    FightFire { load: Load },
    /// Fetch what `load` names, a gun, ammunition or armour, and take it up
    /// ([`arms`]), or a suit for work outside, and put it on ([`outside`]).
    Arm { load: Load },
    /// Carry `count` of the loose stack `item` lying at `source` to the
    /// stockpile tile `target` ([`crate::game::storage::stockpile`]):
    /// into its storage unit, or onto the floor.
    HaulToStockpile {
        item: u64,
        count: u16,
        source: Position,
        target: Position,
    },
}

/// What to fetch for a refinery or a fabricator: `count` of the stack `item` at `source`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Load {
    pub source: Position,
    pub item: u64,
    pub count: u16,
}

/// The claim's owner on ore carried to a refinery: a tile, so no thing with
/// a `PersistId` either.
pub const REFINERY_OWNER: u64 = u64::MAX;

/// Likewise, on materials carried to a fabricator.
pub const FABRICATOR_OWNER: u64 = u64::MAX - 1;

/// Likewise, on what is carried to a machine kept stocked.
pub const STOCKED_OWNER: u64 = u64::MAX - 2;

/// Likewise, on food someone fetches to eat.
pub const EATER_OWNER: u64 = u64::MAX - 3;

/// Likewise, on what is fetched for someone hurt.
pub const CARER_OWNER: u64 = u64::MAX - 4;

/// Likewise, on a fire extinguisher.
pub const FIREFIGHTER_OWNER: u64 = u64::MAX - 5;

/// Likewise, on arms.
pub const ARMING_OWNER: u64 = u64::MAX - 6;

/// The claim's owner on a stack carried to a stockpile: no thing, so no
/// `PersistId` (they start at 1).
pub const STOCKPILE_OWNER: u64 = 0;

impl JobKind {
    /// Where the job starts: where the first walk goes.
    pub fn start(&self) -> Position {
        match *self {
            Self::HaulToBlueprint { source, .. }
            | Self::RefuelReactor { source, .. }
            | Self::HaulToStockpile { source, .. } => source,
            Self::WorkSite { at, .. }
            | Self::ManSensors { console: at }
            | Self::Farm { tray: at }
            | Self::LieDown { bed: at }
            | Self::Body { at, .. }
            | Self::TakeOff { at, .. }
            | Self::CarryToBed { bed: at, .. } => at,
            Self::Stock { load, .. }
            | Self::Eat { load }
            | Self::FightFire { load }
            | Self::Arm { load }
            | Self::Treat { load, .. } => load.source,
            Self::RefineOre { refinery: at, load }
            | Self::Fabricate {
                fabricator: at,
                load,
            } => load.map_or(at, |l| l.source),
        }
    }

    /// Where the job is done: where the last walk goes.
    pub fn place(&self) -> Position {
        match *self {
            Self::HaulToBlueprint { target, .. } | Self::HaulToStockpile { target, .. } => target,
            _ => self.start(),
        }
    }

    /// For a job that fetches a stack: what it is fetched for (the claim's
    /// owner) and the stack, by `PersistId`.
    pub fn fetches(&self) -> Option<(u64, u64)> {
        match *self {
            Self::HaulToBlueprint {
                blueprint,
                source_item,
                ..
            } => Some((blueprint, source_item)),
            Self::RefuelReactor {
                reactor,
                source_item,
                ..
            } => Some((reactor, source_item)),
            Self::HaulToStockpile { item, .. } => Some((STOCKPILE_OWNER, item)),
            Self::RefineOre { load, .. } => load.map(|l| (REFINERY_OWNER, l.item)),
            Self::Fabricate { load, .. } => load.map(|l| (FABRICATOR_OWNER, l.item)),
            Self::Stock { load, .. } => Some((STOCKED_OWNER, load.item)),
            Self::Eat { load } => Some((EATER_OWNER, load.item)),
            Self::Treat { load, .. } => Some((CARER_OWNER, load.item)),
            Self::FightFire { load } => Some((FIREFIGHTER_OWNER, load.item)),
            Self::Arm { load } => Some((ARMING_OWNER, load.item)),
            Self::WorkSite { .. }
            | Self::ManSensors { .. }
            | Self::Farm { .. }
            | Self::CarryToBed { .. }
            | Self::Body { .. }
            | Self::TakeOff { .. }
            | Self::LieDown { .. } => None,
        }
    }

    /// How many it fetches; 0 for a job that fetches nothing.
    pub fn count(&self) -> u16 {
        match *self {
            Self::HaulToBlueprint { count, .. }
            | Self::RefuelReactor { count, .. }
            | Self::HaulToStockpile { count, .. } => count,
            Self::RefineOre { load, .. } | Self::Fabricate { load, .. } => {
                load.map_or(0, |l| l.count)
            }
            Self::Stock { load, .. }
            | Self::Eat { load }
            | Self::FightFire { load }
            | Self::Arm { load }
            | Self::Treat { load, .. } => load.count,
            Self::WorkSite { .. }
            | Self::ManSensors { .. }
            | Self::Farm { .. }
            | Self::CarryToBed { .. }
            | Self::Body { .. }
            | Self::TakeOff { .. }
            | Self::LieDown { .. } => 0,
        }
    }

    /// The stage it starts at.
    fn first_stage(&self) -> JobStage {
        match self {
            Self::HaulToBlueprint { .. }
            | Self::RefuelReactor { .. }
            | Self::Stock { .. }
            | Self::Eat { .. }
            | Self::FightFire { .. }
            | Self::Arm { .. }
            | Self::Treat { .. }
            | Self::RefineOre { load: Some(_), .. }
            | Self::Fabricate { load: Some(_), .. }
            | Self::HaulToStockpile { .. } => JobStage::Fetch,
            Self::WorkSite { .. }
            | Self::ManSensors { .. }
            | Self::Farm { .. }
            | Self::CarryToBed { .. }
            | Self::Body { .. }
            | Self::TakeOff { .. }
            | Self::LieDown { .. }
            | Self::RefineOre { load: None, .. }
            | Self::Fabricate { load: None, .. } => JobStage::Work,
        }
    }
}

/// Where in its job someone is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobStage {
    /// Going for the stack and picking it up.
    Fetch,
    /// Carrying it to the target and putting it down (or loading it in).
    Deliver,
    /// Eating, working on the site, or at the refinery, fabricator or console.
    Work,
}

/// The job someone took from the board, and how far they are. Saved.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobAssignment {
    pub job: JobKind,
    pub stage: JobStage,
    /// The stage's commands were given: it is over once they no longer
    /// work on its site (as [`crate::game::pawn_orders::OrderQueue`]'s).
    pub acted: bool,
}

impl JobAssignment {
    pub fn new(job: JobKind) -> Self {
        Self {
            job,
            stage: job.first_stage(),
            acted: false,
        }
    }
}

/// Whether `who` may take `job`: the one hook every rule about who does what
/// goes through (later, skills). They must be up, not possessed, free of
/// orders, able to get there, and for a haul have room for some of the
/// stack; and neither where they stand nor where the job is may be air
/// that would hurt them ([`is_hazard_tile`]: a suited engineer takes the
/// work at a breach, nobody else); and skilled enough for the work
/// ([`skills::may_take`]: the work's `min_level` in `skills.ron`; a recipe's
/// own for working at a fabricator, though anyone brings it things).
pub fn can_take_job(world: &World, grids: &Grids, who: Entity, job: &JobKind) -> bool {
    job_cost(world, grids, who, job).is_some()
}

/// How far `who` is from starting `job`, in steps; `None` when they can't
/// take it ([`can_take_job`]).
pub(crate) fn job_cost(world: &World, grids: &Grids, who: Entity, job: &JobKind) -> Option<usize> {
    let here = may_start(world, grids, who, job)?;
    steps_to(
        world.resource::<Defs>(),
        grids,
        here,
        job.start(),
        spacewalk::is_suited(world, who),
    )
}

/// Where `who` stands, if nothing but the way there keeps them from `job`:
/// every rule of [`can_take_job`] but the search for a path.
fn may_start(world: &World, grids: &Grids, who: Entity, job: &JobKind) -> Option<Position> {
    if !dispatch::is_free(world, who) {
        return None;
    }
    if crate::game::ai::encounter::danger::is_shunned(world, grids, who, job.start()) {
        return None;
    }
    // Before what they carry is gone through, which takes longer.
    let here = *world.get::<Position>(who)?;
    if in_hazard(world, grids, who, here, job.start()) {
        return None;
    }
    if job_work(world, job).is_some_and(|w| !skills::may_take(world, who, w)) {
        return None;
    }
    if let JobKind::Fabricate {
        fabricator,
        load: None,
    } = *job
    {
        if !crate::game::fabricator::is_able(world, grids, who, fabricator) {
            return None;
        }
    }
    if let Some((_, source_item)) = job.fetches() {
        let item = by_id(world, source_item)?;
        if rules::pickup_room(world, who, item) == 0 {
            return None;
        }
    }
    // Sitting at a console or gardening is no reason to put off the medbay.
    let can_wait = matches!(job, JobKind::ManSensors { .. } | JobKind::Farm { .. });
    if can_wait && is_bleeding(world, who) {
        return None;
    }
    // Nor to a refinery whose fumes nobody has cleared.
    if let JobKind::RefineOre { refinery, .. } = *job {
        let level = grids.get(refinery.grid)?.level(refinery.z)?;
        let front = level.tile_map.heading(refinery.x, refinery.y);
        let (x, y) = front.step(refinery.x, refinery.y)?;
        if in_hazard(world, grids, who, here, refinery.with_xy(x, y)) {
            return None;
        }
    }
    Some(here)
}

/// Whether `who` bleeds, and so has the medbay to go to.
pub(crate) fn is_bleeding(world: &World, who: Entity) -> bool {
    world
        .get::<crate::game::medical::Body>(who)
        .is_some_and(|body| body.is_bleeding())
}

/// The skilled work `job` is, if any (hauling is anyone's): the site's
/// kind of work, refuelling, or refining.
pub(crate) fn job_work(world: &World, job: &JobKind) -> Option<skills::Work> {
    match *job {
        JobKind::WorkSite { site, .. } => {
            let action = world.get::<ConstructionSite>(by_id(world, site)?)?.action;
            Some(skills::work_of(world.resource::<Defs>(), action))
        }
        JobKind::RefuelReactor { .. } => Some(skills::Work::Refuel),
        JobKind::RefineOre { .. } => Some(skills::Work::Refine),
        JobKind::ManSensors { .. } => Some(skills::Work::Sensors),
        JobKind::Farm { .. } => Some(skills::Work::Farm),
        JobKind::Fabricate { load: None, .. } => Some(skills::Work::Fabricate),
        JobKind::Treat { .. } => Some(skills::Work::Treat),
        // Whoever knows medicine prepares them sooner.
        JobKind::Body {
            deed: Deed::Morgue, ..
        } => Some(skills::Work::Treat),
        JobKind::HaulToBlueprint { .. }
        | JobKind::HaulToStockpile { .. }
        | JobKind::CarryToBed { .. }
        | JobKind::Body { .. }
        | JobKind::TakeOff { .. }
        | JobKind::LieDown { .. }
        | JobKind::Stock { .. }
        | JobKind::Eat { .. }
        | JobKind::FightFire { .. }
        | JobKind::Arm { .. }
        | JobKind::Fabricate { .. } => None,
    }
}

/// Whether `who` standing at `here`, or working at `at`, would be in air
/// that hurts them. Where they can't stand on `at` (a site in a wall),
/// they work from beside it: the job is safe if any side is.
fn in_hazard(world: &World, grids: &Grids, who: Entity, here: Position, at: Position) -> bool {
    if world.get::<crate::game::medical::Body>(who).is_none() {
        return false;
    }
    if hurt_by_air(world, grids, who, here) {
        return true;
    }
    let defs = world.resource::<Defs>();
    if can_stand(defs, grids, at) {
        return is_hazard_tile(world, grids, who, at);
    }
    beside(at).all(|(side, _)| is_hazard_tile(world, grids, who, side))
}

/// Whether working at `at` is [`in_hazard`] for everyone with a body who is
/// [unprotected](HazardCheck::is_unprotected), wherever they stand.
fn needs_protection(world: &World, grids: &Grids, at: Position) -> bool {
    let defs = world.resource::<Defs>();
    if can_stand(defs, grids, at) {
        return !safe_unsuited(defs, grids, at);
    }
    beside(at).all(|(side, _)| !safe_unsuited(defs, grids, side))
}

/// Whether the air at `at` would hurt `who`: never someone with no body.
pub(crate) fn hurt_by_air(world: &World, grids: &Grids, who: Entity, at: Position) -> bool {
    world.get::<crate::game::medical::Body>(who).is_some() && is_hazard_tile(world, grids, who, at)
}

/// Let go of `who`'s job, if any, and stop them walking to it. A stack
/// they were bringing is set aside no longer, unless it already lies where
/// it was going: then it stays the blueprint's, carried by nobody.
pub(crate) fn abort(world: &mut World, who: Entity) {
    let Some(assignment) = world.entity_mut(who).take::<JobAssignment>() else {
        return;
    };
    if let Some((owner, source_item)) = assignment.job.fetches() {
        let me = world.get::<PersistId>(who).map(|p| p.0);
        free_haul(world, me, source_item, owner);
    }
    match assignment.job {
        JobKind::LieDown { .. } => crate::game::medical::rest(world, who, false),
        JobKind::CarryToBed { .. } | JobKind::Body { .. } => {
            world.entity_mut(who).remove::<crate::game::pull::Pulling>();
        }
        _ => {}
    }
    if let Some(mut path) = world.get_mut::<Path>(who) {
        path.0.clear();
    }
}

/// The stack `item` that `hauler` was bringing to `blueprint` (or another
/// owner: a reactor).
fn free_haul(world: &mut World, hauler: Option<u64>, item: u64, blueprint: u64) {
    let Some(item) = by_id(world, item) else {
        return;
    };
    let ours = world
        .get::<ReservedFor>(item)
        .is_some_and(|c| c.owner == blueprint && c.hauler.is_some() && c.hauler == hauler);
    if !ours {
        return;
    }
    let bp_at = by_id(world, blueprint).and_then(|bp| world.get::<Position>(bp).copied());
    let at = world.get::<Position>(item).copied();
    match (at, bp_at) {
        (Some(at), Some(bp_at)) if is_in_staging_range(at, bp_at) => delivered(world, item),
        _ => {
            world.entity_mut(item).remove::<ReservedFor>();
        }
    }
}

/// The blueprint with `PersistId` `id`, and where it is.
pub(crate) fn blueprint_by_id(world: &World, id: u64) -> Option<(Entity, Position)> {
    let bp = by_id(world, id)?;
    world.get::<Blueprint>(bp)?;
    Some((bp, *world.get::<Position>(bp)?))
}
