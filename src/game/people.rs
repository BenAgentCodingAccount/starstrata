//! Who counts as a person: the crew, whoever the player possesses, and
//! anyone else with a body (someone the player stopped possessing, say).
//! Possession never decides it, so leaving a body changes nothing about it:
//! it is still drawn, falls, and keeps a door open.

use bevy_ecs::query::{Or, With};
use bevy_ecs::world::{EntityRef, World};

use crate::game::medical::Body;
use crate::game::read;
use crate::game::test_room::{Crew, Player};

/// The query filter for people.
pub type AnyPerson = Or<(With<Body>, With<Crew>, With<Player>)>;

/// Every person, in no fixed order: sort before it can change a result.
/// (Crew and the player get their body in their first tick, so a scene not
/// yet ticked has people without one.)
pub fn people(world: &World) -> impl Iterator<Item = EntityRef<'_>> {
    let bodies = read::with::<Body>(world).map(|(e, _)| e);
    let crew = read::with::<Crew>(world)
        .map(|(e, _)| e)
        .filter(|e| !e.contains::<Body>());
    let player = read::with::<Player>(world)
        .map(|(e, _)| e)
        .filter(|e| !e.contains::<Body>() && !e.contains::<Crew>());
    bodies.chain(crew).chain(player)
}
