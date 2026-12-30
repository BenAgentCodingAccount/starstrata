//! Construction in words.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::{did, happened, Tone, Topic, PLACE};
use crate::game::construction::SiteAction;
use crate::game::defs::Defs;
use crate::game::names::full_name;
use crate::game::world::Position;

/// "a Wall", "an Airlock".
pub fn a(thing: &str) -> String {
    let vowel = thing.starts_with(['A', 'E', 'I', 'O', 'a', 'e', 'i', 'o']);
    format!("{} {thing}", if vowel { "an" } else { "a" })
}

/// What working on `action` did, in the past tense; `was` is the thing
/// that stood there.
fn done(defs: &Defs, action: SiteAction, was: &str) -> String {
    let named = action.label(defs);
    match action {
        SiteAction::Build(_)
        | SiteAction::BuildMaterial(_)
        | SiteAction::Shaped(..)
        | SiteAction::BuildObject(_) => {
            format!("built {}", a(&named))
        }
        SiteAction::Mount { .. } => format!("put up {}", a(&named)),
        SiteAction::Lay(_) => format!("laid {}", a(&named)),
        SiteAction::Deconstruct => format!("deconstructed {}", a(was)),
        SiteAction::Unmount { .. } => "took down a wall fixture".to_string(),
        SiteAction::TakeUp(kind) => format!("took up {}", a(&defs.subfloor(kind).name)),
        SiteAction::Repair(_) | SiteAction::RepairObject(_) => format!("repaired {}", a(was)),
        SiteAction::Refit(_) => format!("changed the parts of {}", a(was)),
    }
}

/// What planned `action` is for: "a Wall".
pub fn planned(defs: &Defs, action: SiteAction) -> String {
    match action {
        SiteAction::Deconstruct | SiteAction::Unmount { .. } | SiteAction::TakeUp(_) => {
            "the work".to_string()
        }
        SiteAction::Repair(_) | SiteAction::RepairObject(_) => "a repair".to_string(),
        SiteAction::Refit(_) => "new parts".to_string(),
        _ => a(&action.label(defs)),
    }
}

/// `who` finished `action` on a tile where `was` stood.
pub fn finished(world: &mut World, who: Entity, action: SiteAction, was: &str) {
    let what = done(world.resource::<Defs>(), action, was);
    let text = format!("{} {what}{PLACE}", full_name(world, who));
    did(world, who, Topic::Construction, text);
}

/// `who` spoilt some of the work on `action`.
pub fn failed(world: &mut World, who: Entity, action: SiteAction, was: &str) {
    let what = match action {
        SiteAction::Deconstruct => format!("deconstructing {}", a(was)),
        SiteAction::Repair(_) | SiteAction::RepairObject(_) => format!("repairing {}", a(was)),
        SiteAction::Refit(_) => format!("changing the parts of {}", a(was)),
        _ => format!("building {}", a(&action.label(world.resource::<Defs>()))),
    };
    let name = full_name(world, who);
    let text = format!("{name} made a mistake {what}{PLACE}: some of the work is lost");
    did(world, who, Topic::Construction, text);
}

/// The `was` at `at` broke.
pub fn destroyed(world: &mut World, at: Position, was: &str) {
    let text = format!("{}{PLACE} was destroyed", capital(&a(was)));
    happened(world, at, Topic::Construction, Tone::Bad, text);
}

/// The floors at `at` and `more` others fell.
pub fn fell(world: &mut World, at: Position, count: usize) {
    let what = match count {
        1 => "A floor".to_string(),
        n => format!("{n} floors"),
    };
    let text = format!("{what}{PLACE} gave way with nothing holding them up");
    happened(world, at, Topic::Construction, Tone::Bad, text);
}

/// `text` with a capital first letter.
pub fn capital(text: &str) -> String {
    let mut chars = text.chars();
    let first = chars.next().map(|c| c.to_ascii_uppercase());
    first.into_iter().chain(chars).collect()
}
