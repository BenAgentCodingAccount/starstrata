//! Telling people which hours to keep ([`crate::game::clock`]).

use bevy_ecs::entity::Entity;

use super::GameEngine;
use crate::game::clock::{Schedule, Slot, HOURS};
use crate::game::persist_index::by_id;

impl GameEngine {
    /// Whoever of the player's people is `id`.
    fn ours(&self, id: u64) -> Option<Entity> {
        by_id(&self.ecs, id).filter(|&who| self.can_command(who))
    }

    /// Put the person `id` on the `shift`th of `day.ron`'s shifts. Whether
    /// there are both.
    pub fn set_shift(&mut self, id: u64, shift: usize) -> bool {
        let day = &self.defs().day;
        let hours = day.shifts.get(shift).map(|s| day.hours_of(s));
        let (Some(who), Some(hours)) = (self.ours(id), hours) else {
            return false;
        };
        self.ecs.entity_mut(who).insert(Schedule(hours));
        true
    }

    /// Have the person `id` spend `hour` of each day on `slot`.
    pub fn set_hour(&mut self, id: u64, hour: u8, slot: Slot) -> bool {
        let Some(who) = self.ours(id).filter(|_| usize::from(hour) < HOURS) else {
            return false;
        };
        let kept = self.ecs.get::<Schedule>(who).copied();
        let mut schedule = kept.unwrap_or(Schedule([Slot::Work; HOURS]));
        schedule.0[usize::from(hour)] = slot;
        self.ecs.entity_mut(who).insert(schedule);
        true
    }
}
