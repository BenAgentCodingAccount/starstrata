//! How people are, and the news when it changes: bleeding, knocked down,
//! critical, dead and of what, and getting better again.

use std::collections::BTreeMap;

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use super::{ActivityLog, Known, News, Tone, Topic};
use crate::game::defs::{Defs, MedicalDef};
use crate::game::medical::hunger::Appetite;
use crate::game::medical::{Body, BodyPart, Organ, Stage};
use crate::game::names::full_name;
use crate::game::people::people;
use crate::game::world::{PersistId, Position};

/// How someone is, as far as the log tells of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Condition {
    bleeding: bool,
    knocked_down: bool,
    critical: bool,
    dead: bool,
    /// Weak with hunger, or worse.
    weak: bool,
}

impl Condition {
    fn of(body: &Body, def: &MedicalDef) -> Self {
        let weak = body.appetite(def) >= Appetite::Weak;
        if body.is_unhurt() && !weak {
            return Self::default();
        }
        let stage = body.stage(def);
        Self {
            bleeding: body.is_bleeding(),
            knocked_down: body.knocked_ticks > 0,
            critical: stage == Stage::Critical,
            dead: stage == Stage::Dead,
            weak: weak && !body.dead,
        }
    }
}

/// Tell what changed in anyone since the last tick.
pub(super) fn notice(world: &mut World) {
    let def = &world.resource::<Defs>().medical;
    let before = &world.resource::<ActivityLog>().conditions;
    let mut now = BTreeMap::new();
    let mut changed: Vec<(u64, Entity, Condition, Condition)> = Vec::new();
    for e in people(world) {
        let (Some(id), Some(body)) = (e.get::<PersistId>(), e.get::<Body>()) else {
            continue;
        };
        let is = Condition::of(body, def);
        let was = before.get(&id.0).copied().unwrap_or_default();
        if is != was {
            changed.push((id.0, e.id(), was, is));
        }
        if is != Condition::default() {
            now.insert(id.0, is);
        }
    }
    if now.len() == before.len() && changed.is_empty() {
        return;
    }
    changed.sort_unstable_by_key(|c| c.0);
    for (_, who, was, is) in changed {
        let name = full_name(world, who);
        for (tone, what) in words(world, who, was, is) {
            let news = News {
                topic: Topic::Combat,
                tone,
                text: format!("{name} {what}"),
                at: world.get::<Position>(who).copied().into_iter().collect(),
                known: Known::of(world, who),
                aloud: false,
            };
            super::tell(world, news);
        }
    }
    world.resource_mut::<ActivityLog>().conditions = now;
}

/// What to say of someone who was `was` and is `is`: the worst news only
/// when it says it all.
fn words(world: &World, who: Entity, was: Condition, is: Condition) -> Vec<(Tone, String)> {
    let def = &world.resource::<Defs>().medical;
    let Some(body) = world.get::<Body>(who) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if is.dead {
        if !was.dead {
            out.push((Tone::Bad, format!("died of {}", cause(body, def))));
        }
        return out;
    }
    if is.bleeding && !was.bleeding {
        let worst = BodyPart::ALL
            .into_iter()
            .max_by_key(|p| (body.bleeding[p.index()], std::cmp::Reverse(p.index())));
        let part = worst.map_or("body", |p| def.part(p).name.as_str());
        out.push((Tone::Warning, format!("is bleeding from the {part}")));
    }
    if was.bleeding && !is.bleeding {
        out.push((Tone::Good, "has stopped bleeding".to_string()));
    }
    if is.weak && !was.weak {
        out.push((Tone::Warning, "is weak with hunger".to_string()));
    }
    if is.critical && !was.critical {
        let of = cause(body, def);
        let text = format!("collapsed unconscious, in critical condition from {of}");
        out.push((Tone::Bad, text));
    } else if is.knocked_down && !was.knocked_down && !is.critical {
        out.push((Tone::Warning, "was knocked down, exhausted".to_string()));
    }
    if was.critical && !is.critical {
        out.push((Tone::Good, "is no longer in critical condition".to_string()));
    } else if was.knocked_down && !is.knocked_down && !is.critical {
        out.push((Tone::Good, "got back up".to_string()));
    }
    out
}

/// What is killing `body`, or did.
fn cause(body: &Body, def: &MedicalDef) -> &'static str {
    if body.blood(def) < def.blood.dead_below {
        return "blood loss";
    }
    let sum = |part: fn(&Body, BodyPart) -> u32| BodyPart::ALL.map(|p| part(body, p)).iter().sum();
    let brute: u32 = sum(|b, p| b.part(p).brute);
    let burn: u32 = sum(|b, p| b.part(p).burn);
    let worst = brute.max(burn).max(body.toxin).max(body.oxy);
    if body.starved > 0 && body.starved >= worst.saturating_sub(body.oxy) {
        return "starvation";
    }
    if body.failed(def, Organ::Brain) && worst < def.health {
        return "brain damage";
    }
    match worst {
        n if n == brute => "their wounds",
        n if n == burn => "burns",
        n if n == body.oxy => "suffocation",
        _ => "poisoning",
    }
}
