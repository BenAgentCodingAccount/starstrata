//! Mood (`docs/design/mood.md`): how each of the player's people feels, 0
//! to 100 ([`Mood`], saved). It drifts toward a plain mood plus all their
//! [`thoughts`]: what is so right now (hunger, pain, the dark, bad air),
//! read from the world each time, and what they remember for a while
//! ([`remember`]: meals, deaths, raids, rescues). The window shows the same
//! list, so nothing that moves mood is hidden. Numbers: `mood.ron`.
//!
//! Good mood works a little faster and bad mood slower ([`work_pct`], which
//! [`crate::game::skills::rate`] asks), possessed or not. It changes the pace
//! of work only, never surgery's odds, aim or what sensors pick up.
//!
//! Only the player's people have moods. Depends on the light and air of the
//! tick it runs in, so it comes after both, and after the bodies' tick.

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::allegiance::allegiance_of;
pub use crate::game::defs::Cause;
use crate::game::defs::{Defs, FoodDef, Work};
use crate::game::fire::{Burning, TileFire};
use crate::game::fun::{self, Fun};
use crate::game::grid::Grids;
use crate::game::medical::exposure::{air_at, dressed, exposure};
use crate::game::medical::hunger::Appetite;
use crate::game::medical::{Body, Stage};
use crate::game::people::people;
use crate::game::read;
use crate::game::schedule::{with_grids, TickCount};
use crate::game::sight::in_sight;
use crate::game::sleep::{is_asleep, Rest};
use crate::game::traits;
use crate::game::world::{PersistId, Position, TileKind};

pub mod breakdown;
#[cfg(test)]
mod breakdown_tests;
pub mod talk;
#[cfg(test)]
mod tests;

/// The best mood, in hundredths of a point.
const BEST: i32 = 100 * 100;

/// How someone feels. Saved.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mood {
    /// In hundredths of a point.
    pub level: u32,
    /// What they remember and the seconds left of it, oldest first.
    pub memories: Vec<(Cause, u32)>,
    /// They are dead, and the others know.
    pub mourned: bool,
    /// Seconds they have been near breaking ([`breakdown`]).
    pub low: u32,
    pub broken: Option<breakdown::Breakdown>,
    /// Seconds before they listen to anyone again ([`talk`]).
    pub unmoved: u32,
    /// Whom they are talking down.
    pub talk: Option<talk::Talk>,
}

impl Mood {
    /// The mood of someone with nothing on their mind.
    pub fn plain(base: u8) -> Self {
        Self {
            level: u32::from(base) * 100,
            ..Self::default()
        }
    }

    /// In whole points, 0 to 100.
    pub fn points(&self) -> u8 {
        (self.level / 100).min(100) as u8
    }
}

/// One thing on someone's mind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Thought {
    pub cause: Cause,
    pub points: i32,
    /// The seconds they still remember it; `None` while it is simply so.
    pub left: Option<u32>,
}

/// What upsets whoever sees it, looked up once for everyone.
struct Sights {
    fires: Vec<Position>,
    dead: Vec<Position>,
}

impl Sights {
    fn of(world: &World) -> Self {
        let at = |e: bevy_ecs::world::EntityRef| e.get::<Position>().copied();
        let tiles = read::with::<TileFire>(world).filter_map(|(e, _)| at(e));
        let items = read::with::<Burning>(world).filter_map(|(e, _)| at(e));
        let bodies = read::with::<Body>(world).filter(|(_, b)| b.dead);
        Self {
            fires: tiles.chain(items).collect(),
            dead: bodies.filter_map(|(e, _)| at(e)).collect(),
        }
    }
}

/// Everything on `who`'s mind: what is so now, then what they remember.
/// Empty for someone without a mood.
pub fn thoughts(world: &World, grids: &Grids, who: Entity) -> Vec<Thought> {
    thoughts_seeing(world, grids, who, &Sights::of(world))
}

fn thoughts_seeing(world: &World, grids: &Grids, who: Entity, sights: &Sights) -> Vec<Thought> {
    let Some(mood) = world.get::<Mood>(who) else {
        return Vec::new();
    };
    let def = &world.resource::<Defs>().mood;
    let now = felt_now(world, grids, who, sights).into_iter();
    let now = now.map(|cause| (cause, None));
    let remembered = mood.memories.iter().map(|&(cause, s)| (cause, Some(s)));
    now.chain(remembered)
        .map(|(cause, left)| Thought {
            cause,
            points: def.thought(cause).points * traits::thought_pct(world, who, cause) / 100,
            left,
        })
        .collect()
}

/// What bothers `who` right now, of body and surroundings.
fn felt_now(world: &World, grids: &Grids, who: Entity, sights: &Sights) -> Vec<Cause> {
    let defs = world.resource::<Defs>();
    let (def, medical) = (&defs.mood, &defs.medical);
    let mut out = Vec::new();
    let Some(body) = world.get::<Body>(who) else {
        return out;
    };
    match body.appetite(medical) {
        Appetite::Fed => {}
        Appetite::Hungry => out.push(Cause::Hungry),
        Appetite::Weak => out.push(Cause::Weak),
        Appetite::Starving => out.push(Cause::Starving),
    }
    match body.stage(medical) {
        Stage::Fine => {}
        Stage::Hurt => out.push(Cause::Pain),
        _ => out.push(Cause::BadPain),
    }
    if let Some(rest) = world.get::<Rest>(who).map(Rest::pct) {
        match &defs.day.rest {
            d if rest < d.worn_below => out.push(Cause::WornOut),
            d if rest < d.tired_below => out.push(Cause::Tired),
            _ => {}
        }
    }
    if let Some(fun) = world.get::<Fun>(who).map(Fun::pct) {
        match &defs.day.fun {
            d if fun < d.bored_below => out.push(Cause::Bored),
            d if fun >= d.glad_from => out.push(Cause::Amused),
            _ => {}
        }
    }
    let Some(&at) = world.get::<Position>(who) else {
        return out;
    };
    let Some(level) = grids.get(at.grid).and_then(|g| g.level(at.z)) else {
        return out;
    };
    // Out in space the dark and the cold are what one expects.
    let outside = matches!(
        level.tile_map.tile(at.x, at.y),
        None | Some(TileKind::Space)
    );
    let lit = outside || !level.light.light(at.x, at.y).is_dark();
    if !lit && !is_asleep(world, who) {
        out.push(Cause::Dark);
    }
    let breath = exposure(world, grids, who, body);
    if !breath.breath_ok || breath.hypercapnia || breath.vacuum {
        out.push(Cause::BadAir);
    }
    let air = air_at(grids, at);
    if air.pressure_pa() >= medical.vacuum.below_pa {
        let (cold, hot) = (
            air.temperature < def.cold_below,
            air.temperature > def.hot_above,
        );
        if cold || hot {
            let gear = dressed(world, who).gear;
            if cold && gear.cold_pct < 50 {
                out.push(Cause::Cold);
            }
            if hot && gear.heat_pct < 50 {
                out.push(Cause::Hot);
            }
        }
    }
    let sees = |there: &Position| {
        (there.grid, there.z) == (at.grid, at.z)
            && there.x.abs_diff(at.x).max(there.y.abs_diff(at.y)) <= def.near
            && in_sight(defs, level, at.xy(), there.xy())
    };
    if sights.fires.iter().any(sees) {
        out.push(Cause::Fire);
    }
    if sights.dead.iter().any(sees) {
        out.push(Cause::Body);
    }
    out
}

/// `who`'s mood with nothing on their mind, by their nature, in points.
pub fn plain(world: &World, who: Entity) -> u8 {
    let base = i32::from(world.resource::<Defs>().mood.base);
    let nature: i32 = traits::of(world, who).map(|t| t.mood).sum();
    (base + nature).clamp(0, 100) as u8
}

/// Where `who`'s mood is heading with `thoughts` on their mind, in points.
pub fn heading_for(world: &World, who: Entity, thoughts: &[Thought]) -> u8 {
    let base = i32::from(plain(world, who));
    let sum: i32 = thoughts.iter().map(|t| t.points).sum();
    (base + sum).clamp(0, 100) as u8
}

/// `who` remembers `cause` from now on.
pub fn remember(world: &mut World, who: Entity, cause: Cause) {
    let def = world.resource::<Defs>().mood.thought(cause);
    let (secs, stacks) = (def.secs, def.stacks);
    if let Some(mut mood) = world.get_mut::<Mood>(who) {
        let same = |c: Cause| c == cause || (cause.is_meal() && c.is_meal());
        mood.memories.retain(|&(c, _)| stacks || !same(c));
        mood.memories.push((cause, secs));
    }
}

/// All of the player's people remember `cause`, but for `except`.
pub fn everyone_remembers(world: &mut World, cause: Cause, except: Option<Entity>) {
    for who in ours(world) {
        if Some(who) != except {
            remember(world, who, cause);
        }
    }
}

/// `who` ate `food`.
pub fn ate(world: &mut World, who: Entity, food: &FoodDef) {
    let much = world.resource::<Defs>().day.fun.meal;
    fun::enjoy(world, who, much);
    let cause = match food.taste {
        0 => Cause::RawMeal,
        1 => return,
        2 => Cause::PlainMeal,
        _ => Cause::FineMeal,
    };
    remember(world, who, cause);
}

/// How well `who`'s mood has them do `work`, in percent.
pub fn work_pct(world: &World, who: Entity, work: Work) -> u32 {
    if matches!(work, Work::Surgery | Work::Shooting | Work::Sensors) {
        return 100;
    }
    pace_pct(world, who)
}

/// How fast `who`'s mood has them work, in percent.
pub fn pace_pct(world: &World, who: Entity) -> u32 {
    let def = &world.resource::<Defs>().mood;
    match world.get::<Mood>(who).map(Mood::points) {
        Some(n) if n >= def.good_from => def.good_work_pct,
        Some(n) if n < def.bad_below => def.bad_work_pct,
        _ => 100,
    }
}

/// The player's living people, in no fixed order: nothing done to one of
/// them here touches another.
fn ours(world: &World) -> Vec<Entity> {
    people(world)
        .filter(|e| e.get::<Body>().is_some_and(|b| !b.dead))
        .map(|e| e.id())
        .filter(|&e| allegiance_of(world, e).is_player())
        .collect()
}

/// Talking to the broken goes on each tick. Once a second: whoever just joined gets a mood, the newly dead are
/// mourned, memories fade, moods drift, and breakdowns come and go.
pub fn mood_system(world: &mut World) {
    talk::talk_all(world);
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    let def = &world.resource::<Defs>().mood;
    let (every, drift) = (u64::from(def.every), def.drift);
    if !(tick + 1).is_multiple_of(every) {
        return;
    }
    let everyone = ours(world);
    for &who in &everyone {
        if world.get::<Mood>(who).is_none() {
            let mood = Mood::plain(plain(world, who));
            world.entity_mut(who).insert(mood);
        }
    }
    mourn(world);
    let next: Vec<(Entity, u8)> = with_grids(world, |world, grids| {
        let sights = Sights::of(world);
        let heading = |&who: &Entity| {
            let thoughts = thoughts_seeing(world, grids, who, &sights);
            (who, heading_for(world, who, &thoughts))
        };
        everyone.iter().map(heading).collect()
    });
    for (who, to) in next {
        if let Some(mut mood) = world.get_mut::<Mood>(who) {
            let (now, to, step) = (mood.level as i32, i32::from(to) * 100, drift as i32);
            mood.level = (now + (to - now).clamp(-step, step)).clamp(0, BEST) as u32;
            mood.memories.retain_mut(|(_, left)| {
                *left = left.saturating_sub(1);
                *left > 0
            });
        }
    }
    // Rolls dice, so in `PersistId` order.
    let mut ordered: Vec<(u64, Entity)> = everyone
        .iter()
        .filter_map(|&who| Some((world.get::<PersistId>(who)?.0, who)))
        .collect();
    ordered.sort_unstable();
    for (_, who) in ordered {
        breakdown::brood(world, who);
    }
}

/// Everyone remembers those of theirs who died since the last look.
fn mourn(world: &mut World) {
    let lost: Vec<Entity> = read::with_both::<Mood, Body>(world)
        .filter(|(_, mood, body)| body.dead && !mood.mourned)
        .map(|(e, ..)| e.id())
        .collect();
    for who in lost {
        everyone_remembers(world, Cause::CrewmateDied, Some(who));
        if let Some(mut mood) = world.get_mut::<Mood>(who) {
            mood.mourned = true;
        }
    }
}
