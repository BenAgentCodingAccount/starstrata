//! Morale (`docs/design/reactions.md`; numbers in `morale.ron`): one way to
//! work out how someone's nerve holds, for whatever asks. [`nerve`] is what
//! they bring along, mood and traits; [`numbers`] what the situation adds.
//! Both are points of a percent to add to the odds of a [`roll`].

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::defs::Defs;
use crate::game::mood::{self, Mood};
use crate::game::rng::SimRng;
use crate::game::traits;

/// What it takes nerve for. (To speak up, say, would be another.)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nerve {
    Fight,
}

/// `who`'s own nerve, from mood and traits.
pub fn nerve(world: &World, who: Entity, kind: Nerve) -> i32 {
    let defs = world.resource::<Defs>();
    let plain = mood::plain(world, who);
    let points = world.get::<Mood>(who).map_or(plain, |m| m.points());
    let mood = (i32::from(points) - i32::from(plain)) * defs.morale.nerve.per_mood / 100;
    let traits: i32 = match kind {
        Nerve::Fight => traits::of(world, who).map(|t| t.nerve).sum(),
    };
    mood + traits
}

/// What it does to be `ours` against `theirs`, oneself counted.
pub fn numbers(defs: &Defs, ours: usize, theirs: usize) -> i32 {
    let def = &defs.morale.nerve;
    let more = ours as i32 - theirs as i32;
    (more * def.per_head).clamp(-def.most_heads, def.most_heads)
}

/// Whether something with odds of `pct` percent happens. Never quite sure
/// either way.
pub fn roll(world: &mut World, pct: i32) -> bool {
    let pct = pct.clamp(2, 98) as u32;
    world.resource_mut::<SimRng>().range(0, 99) < pct
}
