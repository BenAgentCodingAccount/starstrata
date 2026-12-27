//! Grades: how good some of a material is, from 1 to 10. A grade changes
//! nothing about what the material is like, so what it can be used for stays
//! the same; it raises or lowers what is made of it
//! ([`super::formula::Inputs`]).
//!
//! What is just any of its kind is of grade [`NORMAL`] and has no variant.
//! The rock it is mined from sets it ([`crate::game::mining::vein_grade`])
//! and refining keeps it.

use bevy_ecs::world::World;

use super::{ItemVariants, VariantId, VariantRecord};
use crate::game::defs::Defs;

/// The grade of what is just any of its kind.
pub const NORMAL: u8 = 5;
/// The best there is; the worst is 1.
pub const FINEST: u8 = 10;

/// What a thing of `grade` is called.
pub fn word(grade: u8) -> &'static str {
    match grade {
        0..=2 => "poor",
        3..=4 => "plain",
        5..=6 => "normal",
        7..=8 => "good",
        _ => "superb",
    }
}

/// The grade of something of `variant`.
pub fn grade_of(variants: &ItemVariants, variant: Option<VariantId>) -> u8 {
    let record = variant.and_then(|id| variants.get(id));
    record.and_then(|r| r.grade).unwrap_or(NORMAL)
}

/// The variant item kind `item` of `grade` is: none for a normal one, or a
/// kind that comes in no grades.
pub fn graded(world: &mut World, item: u16, grade: u8) -> Option<VariantId> {
    let material = world.resource::<Defs>().crafting.material(item);
    let differs = material.is_some_and(|m| m.graded) && grade != NORMAL;
    differs.then(|| {
        let record = VariantRecord::of_grade(item, grade.clamp(1, FINEST));
        world.resource_mut::<ItemVariants>().intern(record)
    })
}
