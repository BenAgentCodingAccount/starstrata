//! Skills: how good each person is at each kind of work, 0 to 10
//! ([`Skills`], saved). The rules are `skills.ron`
//! ([`crate::game::defs::SkillsDef`]); this module is what the rest of
//! the simulation asks:
//!
//! - who may take a job ([`may_take`]: the work's `min_level`; orders are
//!   not held to it), and who of equals goes first (the higher [`level`]);
//! - how fast a site goes ([`rate`]: the possessed person's own, higher);
//! - whether finishing fails ([`fails`]: a roll of the `SimRng`, made
//!   only when the chance is above 0);
//! - what doing work teaches, and when a level is gained ([`practise`]);
//! - a surgery step's chance and the AI's aim error ([`rate`] too).
//!
//! Someone without `Skills` (spawned before skills, or by a test) has the
//! levels of plain crew.

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::construction::SiteAction;
use crate::game::defs::{Boost, Defs, Who};
pub use crate::game::defs::{Skill, Work, MAX_SKILL, SKILL_COUNT};
use crate::game::engine::PossessedActor;
use crate::game::medical::hunger::Appetite;
use crate::game::medical::Body;
use crate::game::rng::SimRng;
use crate::game::routine::CrewRole;

mod practice;
#[cfg(test)]
mod practice_tests;
#[cfg(test)]
mod tests;

pub use practice::{is_growing, learn, practise, progress, Amount, Practice};

/// A person's level in each skill, by [`Skill::index`]. Saved.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skills(pub [u8; SKILL_COUNT]);

impl Skills {
    /// The level in `skill`.
    pub fn level(&self, skill: Skill) -> u8 {
        self.0[skill.index()]
    }
}

/// Give `who`, a new person of kind `kind` and `role`, their starting
/// levels (`skills.ron`); nothing in a world without the `Defs`.
pub fn give(world: &mut World, who: Entity, kind: Who, role: Option<CrewRole>) {
    let Some(defs) = world.get_resource::<Defs>() else {
        return;
    };
    let levels = defs.skills.starting(kind, role);
    world.entity_mut(who).insert(Skills(levels));
}

/// `who`'s level in `skill`.
pub fn level(world: &World, who: Entity, skill: Skill) -> u8 {
    match world.get::<Skills>(who) {
        Some(skills) => skills.level(skill),
        None => world.resource::<Defs>().skills.starting(Who::Crew, None)[skill.index()],
    }
}

/// `who`'s level in the skill `work` goes by.
pub fn work_level(world: &World, who: Entity, work: Work) -> u8 {
    let skill = world.resource::<Defs>().skills.work(work).skill;
    level(world, who, skill)
}

/// The kind of work a site for `action` is.
pub fn work_of(defs: &Defs, action: SiteAction) -> Work {
    match action {
        SiteAction::Build(s) if defs.skills.machines.contains(&s) => Work::Machines,
        SiteAction::BuildObject(_) | SiteAction::Refit(_) => Work::Machines,
        SiteAction::Build(_)
        | SiteAction::BuildMaterial(_)
        | SiteAction::Shaped(..)
        | SiteAction::Mount { .. }
        | SiteAction::Lay(_) => Work::Build,
        SiteAction::Deconstruct | SiteAction::Unmount { .. } | SiteAction::TakeUp(_) => {
            Work::Deconstruct
        }
        SiteAction::Repair(_) | SiteAction::RepairObject(_) => Work::Repair,
    }
}

/// Whether `who` is skilled enough to take `work` as a job.
pub fn may_take(world: &World, who: Entity, work: Work) -> bool {
    let min = world.resource::<Defs>().skills.work(work).min_level;
    work_level(world, who, work) >= min
}

/// How well `who` does `work`, in percent of a plain worker: the
/// possessed person's rate when they are the one possessed.
pub fn rate(world: &World, who: Entity, work: Work) -> u32 {
    let skill = world.resource::<Defs>().skills.work(work).skill;
    rate_by(world, who, work, skill)
}

/// [`rate`], going by `skill` in place of the work's own.
pub fn rate_by(world: &World, who: Entity, work: Work, skill: Skill) -> u32 {
    let def = world.resource::<Defs>().skills.work(work);
    let level = level(world, who, skill);
    let possessed = world
        .get_resource::<PossessedActor>()
        .is_some_and(|p| p.0 == Some(who));
    let rate = if possessed {
        def.possessed.at(level)
    } else {
        def.rate.at(level)
    };
    // Weak with hunger, all work goes slower; a good meal helps.
    let hunger = &world.resource::<Defs>().medical.hunger;
    let rate = match crate::game::medical::hunger::appetite(world, who) {
        Appetite::Fed | Appetite::Hungry => rate,
        _ => rate * hunger.weak_work_pct / 100,
    };
    let rate = rate * crate::game::mood::work_pct(world, who, work) / 100;
    let body = world.get::<Body>(who).filter(|b| !b.dead);
    // As good as their hands, and their eyes to aim.
    let rate = rate * body.map_or(1000, |b| handy(b, work)) / 1000;
    match body.and_then(|b| b.boost) {
        Some((Boost::Energy, _)) if work != Work::Shooting => rate * hunger.energy_work_pct / 100,
        Some((Boost::Steady, _)) if work == Work::Shooting => rate * hunger.steady_aim_pct / 100,
        _ => rate,
    }
}

/// How well `body` does `work` for its arms and eyes, in 1/1000.
fn handy(body: &Body, work: Work) -> u32 {
    let (hands, eyes) = (body.abilities.work, body.abilities.sight);
    match work {
        // Two hands steady a gun, but one does.
        Work::Shooting => u32::from(eyes) * (1000 + u32::from(hands)) / 2000,
        _ => hands.into(),
    }
}

/// Whether `who` has a hand that is good for any work.
pub fn has_hands(world: &World, who: Entity) -> bool {
    world.get::<Body>(who).is_none_or(|b| b.abilities.work > 0)
}

/// The chance, in 1/1000, that `who` finishing `work` fails.
pub fn fail_permille(world: &World, who: Entity, work: Work) -> u32 {
    let def = world.resource::<Defs>().skills.work(work);
    def.fail_permille.at(work_level(world, who, work)).min(1000)
}

/// Whether `who` finishing `work` fails: a roll of the `SimRng`, made
/// only when the chance is above 0 (so work that never fails draws
/// nothing).
pub fn fails(world: &mut World, who: Entity, work: Work) -> bool {
    let chance = fail_permille(world, who, work);
    chance > 0 && world.resource_mut::<SimRng>().range(1, 1000) <= chance
}
