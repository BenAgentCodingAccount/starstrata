//! Skills in words: levels gained.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::{tell, Known, News, Tone, Topic};
use crate::game::defs::Skill;
use crate::game::names::full_name;
use crate::game::world::Position;

/// `who` went up in `skill`, from one level to another. Only told of the
/// player's own people: nobody sees another's skill.
pub fn levelled(world: &mut World, who: Entity, skill: Skill, (was, now): (u8, u8)) {
    if Known::of(world, who) != Known::Always {
        return;
    }
    let text = format!(
        "{} got better at {skill:?}: level {was} → {now}",
        full_name(world, who)
    );
    let at = world.get::<Position>(who).copied();
    let news = News {
        topic: Topic::Skills,
        tone: Tone::Good,
        text,
        at: at.into_iter().collect(),
        known: Known::Always,
        aloud: false,
    };
    tell(world, news);
}
