//! Getting better by doing: experience in each skill ([`Practice`],
//! saved), earned by the work it governs and spent on levels. How much
//! work earns, and what a level costs, is `skills.ron` (`practice` of each
//! work, `levels`).
//!
//! [`practise`] is called where the work happens: a tick of work on a site
//! or at a refinery, a site finished, fuel loaded, someone treated, a
//! surgery step, a shot, a hit on an enemy. Nothing here is random, and
//! skills never fall. A level gained is told to the activity log.

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use super::{Skill, Skills, Work, MAX_SKILL, SKILL_COUNT};
use crate::game::defs::Defs;
use crate::game::schedule::TickCount;

/// What someone has learnt since they were last a level lower, by
/// [`Skill::index`]. Given with their first experience; without it they
/// have none. Saved.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Practice {
    /// Experience towards the next level: less than it costs, and 0 at the
    /// highest.
    pub xp: [u32; SKILL_COUNT],
    /// The tick each last grew in.
    pub grew: [Option<u64>; SKILL_COUNT],
}

/// How much of `work` was done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Amount {
    /// A tick of it; for shooting, a shot.
    Tick,
    /// It was finished; for shooting, an enemy was hit.
    Done,
}

/// `who` did `amount` of `work`: they earn its experience in its skill,
/// and any levels that pays for. Nothing for someone without [`Skills`] or
/// at the highest level.
pub fn practise(world: &mut World, who: Entity, work: Work, amount: Amount) {
    let Some(defs) = world.get_resource::<Defs>() else {
        return;
    };
    let def = defs.skills.work(work);
    let earned = match amount {
        Amount::Tick => def.practice.tick,
        Amount::Done => def.practice.done,
    };
    learn(world, who, def.skill, earned);
}

/// `who` earns `earned` experience in `skill`, as [`practise`] gives it.
pub fn learn(world: &mut World, who: Entity, skill: Skill, earned: u32) {
    let (Some(defs), Some(skills)) = (world.get_resource::<Defs>(), world.get::<Skills>(who))
    else {
        return;
    };
    let i = skill.index();
    let was = skills.level(skill);
    if earned == 0 || was >= MAX_SKILL {
        return;
    }
    let mut practice = world.get::<Practice>(who).copied().unwrap_or_default();
    let mut level = was;
    let mut xp = practice.xp[i].saturating_add(earned);
    while let Some(cost) = defs.skills.level_cost(level).filter(|&cost| xp >= cost) {
        xp -= cost;
        level += 1;
    }
    practice.xp[i] = if level < MAX_SKILL { xp } else { 0 };
    practice.grew[i] = Some(now(world));
    world.entity_mut(who).insert(practice);
    if level > was {
        if let Some(mut skills) = world.get_mut::<Skills>(who) {
            skills.0[i] = level;
        }
        crate::game::activity::skills::levelled(world, who, skill, (was, level));
    }
}

/// `who`'s experience towards their next level in `skill`, and what that
/// level costs (`None` at the highest).
pub fn progress(world: &World, who: Entity, skill: Skill) -> (u32, Option<u32>) {
    let xp = world
        .get::<Practice>(who)
        .map_or(0, |p| p.xp[skill.index()]);
    let level = super::level(world, who, skill);
    (xp, world.resource::<Defs>().skills.level_cost(level))
}

/// Whether `who` earned experience in `skill` within the last
/// `growing_ticks` (`skills.ron`).
pub fn is_growing(world: &World, who: Entity, skill: Skill) -> bool {
    let window = u64::from(world.resource::<Defs>().skills.growing_ticks);
    let grew = world
        .get::<Practice>(who)
        .and_then(|p| p.grew[skill.index()]);
    grew.is_some_and(|tick| now(world).saturating_sub(tick) < window)
}

fn now(world: &World) -> u64 {
    world.get_resource::<TickCount>().map_or(0, |t| t.0)
}
