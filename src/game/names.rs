//! What people are called. A name follows from the person's `PersistId`
//! alone, so nobody has to be given one: people in saves made before there
//! were names have them, it costs no random numbers, and it never changes.
//! No two people of a game share one until [`FIRST`] times [`LAST`] ids.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::allegiance::allegiance_of;
use crate::game::grid::GridOwner;
use crate::game::world::PersistId;

/// Changing, moving or adding to either list renames everyone.
const FIRST: [&str; 64] = [
    "Mara", "Tomas", "Ines", "Joss", "Petra", "Anton", "Leila", "Marcus", "Yuki", "Dmitri", "Rosa",
    "Emil", "Nadia", "Oskar", "Priya", "Callum", "Freya", "Hassan", "Greta", "Ivo", "Sanne",
    "Kwame", "Lucia", "Bram", "Tessa", "Rafael", "Astrid", "Nils", "Zara", "Viktor", "Odile",
    "Samir", "Hanna", "Piet", "Carmen", "Elias", "Noor", "Felix", "Wanda", "Jonas", "Amara",
    "Stefan", "Bianca", "Teo", "Saskia", "Omar", "Klara", "Dario", "Maeve", "Anders", "Selma",
    "Ravi", "Edith", "Luka", "Imani", "Karel", "Thea", "Mateo", "Rhea", "Gustav", "Nina", "Idris",
    "Vera", "Caspar",
];
const LAST: [&str; 61] = [
    "Voss",
    "Okafor",
    "Lindqvist",
    "Moreau",
    "Tanaka",
    "Petrov",
    "Hale",
    "Castellan",
    "Brandt",
    "Osei",
    "Kovac",
    "Marsh",
    "Delgado",
    "Novak",
    "Reyes",
    "Falk",
    "Achebe",
    "Sorensen",
    "Vance",
    "Iyer",
    "Kessler",
    "Dorn",
    "Haddad",
    "Rourke",
    "Salo",
    "Mbeki",
    "Vidal",
    "Crane",
    "Ostrow",
    "Lange",
    "Farrow",
    "Demir",
    "Holt",
    "Santos",
    "Weiss",
    "Quill",
    "Nakamura",
    "Bishop",
    "Ferro",
    "Lund",
    "Adeyemi",
    "Stroud",
    "Kaplan",
    "Rask",
    "Pereira",
    "Thorne",
    "Zeman",
    "Garrow",
    "Sato",
    "Mercer",
    "Bakker",
    "Royce",
    "Halloran",
    "Vega",
    "Sterling",
    "Ibarra",
    "Koenig",
    "Pell",
    "Amari",
    "Drake",
    "Nyberg",
];

/// The name of the person with `PersistId` `id`.
pub fn name_of(id: u64) -> String {
    let all = (FIRST.len() * LAST.len()) as u64;
    // A step that shares no factor with `all` meets every pair once.
    let n = (id % all * 2_617 + 1_201) % all;
    let first = FIRST[(n % FIRST.len() as u64) as usize];
    let last = LAST[(n / FIRST.len() as u64) as usize];
    format!("{first} {last}")
}

/// Whether someone can be called `first` `last`.
pub fn is_name(first: &str, last: &str) -> bool {
    FIRST.contains(&first) && LAST.contains(&last)
}

/// What `who` does, in a word.
pub fn role_name(world: &World, who: Entity) -> &'static str {
    match (
        allegiance_of(world, who),
        world.get::<crate::game::world::CrewRole>(who),
    ) {
        (GridOwner::Faction(_), _) => "Raider",
        (_, Some(role)) => role.0.name(),
        (GridOwner::Player, None) => "Crew",
        (GridOwner::Neutral, None) => "Civilian",
    }
}

/// `who`'s name.
pub fn person_name(world: &World, who: Entity) -> String {
    world
        .get::<PersistId>(who)
        .map_or("Someone".to_string(), |id| name_of(id.0))
}

/// `who`'s name and what they do: "Mara Voss (Engineer)".
pub fn full_name(world: &World, who: Entity) -> String {
    format!("{} ({})", person_name(world, who), role_name(world, who))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn own((a, b): (&str, &str)) -> (String, String) {
        (a.to_string(), b.to_string())
    }

    #[test]
    fn everyone_has_a_name_of_their_own() {
        let all = (FIRST.len() * LAST.len()) as u64;
        let names: HashSet<String> = (0..all).map(name_of).collect();
        assert_eq!(names.len() as u64, all);
        assert_eq!(name_of(7), name_of(7));
        let (first, last) = name_of(7).split_once(' ').map(own).unwrap();
        assert!(is_name(&first, &last) && !is_name(&last, &first));
        // People come one after the other: neighbours share neither name.
        for id in 1..200 {
            let (a, b) = (name_of(id), name_of(id + 1));
            let (a, b) = (a.split_once(' ').unwrap(), b.split_once(' ').unwrap());
            assert!(a.0 != b.0 && a.1 != b.1, "{a:?} {b:?}");
        }
    }
}
