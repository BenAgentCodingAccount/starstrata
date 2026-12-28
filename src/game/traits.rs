//! Personality traits (`traits.ron`): given once, to a new game's crew and to
//! whoever joins, and kept for good. What they do is asked where it matters:
//! nerve by [`crate::game::morale`], mood by [`crate::game::mood`].

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::defs::{Cause, Defs, Trait, TraitDef};
use crate::game::rng::SimRng;
use crate::game::sector::SectorMap;
use crate::game::sleep::ours;
use crate::game::world::PersistId;

/// Someone's traits, in the order of [`Trait::ALL`]. Saved.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Traits(pub Vec<Trait>);

/// What each of `who`'s traits does.
pub fn of(world: &World, who: Entity) -> impl Iterator<Item = &TraitDef> {
    let defs = &world.resource::<Defs>().traits;
    let has = world.get::<Traits>(who).map_or(&[][..], |t| &t.0);
    has.iter().map(|&kind| defs.of(kind))
}

/// How much `cause` moves `who`, in percent.
pub fn thought_pct(world: &World, who: Entity, cause: Cause) -> i32 {
    let felt = of(world, who).flat_map(|t| t.thoughts.iter());
    felt.filter(|(c, _)| *c == cause)
        .fold(100, |all, (_, pct)| all * pct / 100)
}

/// Each of the player's people without traits gets theirs. They go by the
/// person and the game's map seed, so a new game has other people and no
/// other roll changes.
pub fn give_traits(world: &mut World) {
    let map = world.get_resource::<SectorMap>();
    let map = map.map_or(0, |m| m.sites.iter().fold(0, |all, site| all ^ site.seed));
    for who in ours(world) {
        if world.get::<Traits>(who).is_some() {
            continue;
        }
        let id = world.get::<PersistId>(who).map_or(0, |p| p.0);
        let mut rng = SimRng::new(map ^ id.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let traits = roll(world.resource::<Defs>(), &mut rng);
        world.entity_mut(who).insert(traits);
    }
}

fn roll(defs: &Defs, rng: &mut SimRng) -> Traits {
    let def = &defs.traits;
    let all: u32 = def.counts.iter().sum();
    let mut left = rng.range(0, all - 1);
    let count = def.counts.iter().position(|&weight| {
        let here = left < weight;
        left = left.saturating_sub(weight);
        here
    });
    let mut has: Vec<Trait> = Vec::new();
    for _ in 0..count.unwrap_or(0) {
        let clash = |t: &&TraitDef| has.iter().any(|&h| def.of(h).about == t.about);
        let open: Vec<Trait> = (def.traits.iter().filter(|t| !clash(t)))
            .map(|t| t.kind)
            .collect();
        if open.is_empty() {
            break;
        }
        has.push(open[rng.range(0, open.len() as u32 - 1) as usize]);
    }
    has.sort_unstable();
    Traits(has)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_has_two_traits_about_the_same_and_people_differ() {
        let defs = Defs::builtin();
        let mut rng = SimRng::new(3);
        let mut counts = [0; 3];
        for _ in 0..500 {
            let Traits(has) = roll(defs, &mut rng);
            counts[has.len()] += 1;
            if let [a, b] = has[..] {
                assert_ne!(defs.traits.of(a).about, defs.traits.of(b).about);
            }
        }
        assert!(counts.iter().all(|&n| n > 50), "{counts:?}");
    }
}
