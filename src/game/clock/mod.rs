//! The ship's clock and the hours people keep (`docs/design/mood.md`, step 2;
//! numbers in `day.ron`). The time is worked out from the tick count alone
//! ([`time_at`]), so nothing about it is saved.
//!
//! A person's [`Schedule`] says what each hour is for: work, when they take
//! jobs off the board ([`is_on_shift`], asked by [`crate::game::jobs`]); free
//! time; and sleep. Off shift they still see to fires, the hurt and
//! themselves, answer the alarm and do as they are ordered. Without a
//! schedule, as in the scenes tests are made of, they are always at work.
//! It means nothing to the possessed.

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::allegiance::allegiance_of;
use crate::game::defs::Defs;
pub use crate::game::defs::{DayDef, Slot, HOURS};
use crate::game::medical::Body;
use crate::game::people::people;
use crate::game::routine::Phase;
use crate::game::schedule::TickCount;
use crate::game::sleep::is_spent;
use crate::game::test_room::Crew;
use crate::game::world::PersistId;

/// What each hour of the day is for, from midnight on. Saved.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Schedule(pub [Slot; HOURS]);

/// A time on the ship's clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShipTime {
    /// From 1.
    pub day: u32,
    pub hour: u8,
    pub minute: u8,
}

/// The time once `tick` ticks have run.
pub fn time_at(def: &DayDef, tick: u64) -> ShipTime {
    let hour_ticks = u64::from(def.hour_ticks);
    let since = tick + u64::from(def.starts_at) * hour_ticks;
    let hours = since / hour_ticks;
    let day = HOURS as u64;
    ShipTime {
        day: (hours / day + 1) as u32,
        hour: (hours % day) as u8,
        minute: (since % hour_ticks * 60 / hour_ticks) as u8,
    }
}

/// The time now.
pub fn now(world: &World) -> ShipTime {
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    time_at(&world.resource::<Defs>().day, tick)
}

/// What `who` should be doing at this hour.
pub fn slot(world: &World, who: Entity) -> Slot {
    match world.get::<Schedule>(who) {
        Some(schedule) => schedule.0[usize::from(now(world).hour)],
        None => Slot::Work,
    }
}

/// Whether `who` takes jobs now: it is their shift, and they are fit for it
/// ([`is_spent`]).
pub fn is_on_shift(world: &World, who: Entity) -> bool {
    slot(world, who) == Slot::Work && !is_spent(world, who)
}

/// Where `who`'s routine has them at this hour.
pub fn phase(world: &World, who: Entity) -> Phase {
    match is_on_shift(world, who) {
        true => Phase::Work,
        false => Phase::Home,
    }
}

/// Give each of the player's crew without a schedule the shift the fewest of
/// them keep, so that somebody is always up.
pub fn give_schedules(world: &mut World) {
    let day = &world.resource::<Defs>().day;
    let shifts: Vec<[Slot; HOURS]> = day.shifts.iter().map(|s| day.hours_of(s)).collect();
    let mut kept = vec![0usize; shifts.len()];
    let mut without = Vec::new();
    for person in people(world) {
        let lives = person.get::<Body>().is_none_or(|b| !b.dead);
        if !lives || !person.contains::<Crew>() || !allegiance_of(world, person.id()).is_player() {
            continue;
        }
        match person.get::<Schedule>() {
            Some(s) => {
                if let Some(i) = shifts.iter().position(|hours| *hours == s.0) {
                    kept[i] += 1;
                }
            }
            None => without.extend(person.get::<PersistId>().map(|id| (id.0, person.id()))),
        }
    }
    without.sort_unstable();
    for (_, who) in without {
        let Some(i) = (0..shifts.len()).min_by_key(|&i| kept[i]) else {
            return;
        };
        kept[i] += 1;
        world.entity_mut(who).insert(Schedule(shifts[i]));
    }
}

#[cfg(test)]
mod tests;
