//! The ship's clock and everyone's hours, for viewports.

use crate::game::clock::{now, time_at, Schedule, ShipTime, Slot, HOURS};
use crate::game::GameEngine;

/// The hours one of the player's people keeps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleRow {
    /// Their `PersistId`.
    pub id: u64,
    pub name: String,
    /// What each hour is for, from midnight on.
    pub hours: [Slot; HOURS],
    /// Which of `day.ron`'s shifts that is, if one.
    pub shift: Option<usize>,
}

impl GameEngine {
    /// The time on the ship's clock.
    pub fn ship_time(&self) -> ShipTime {
        now(&self.ecs)
    }

    /// The time on it once `tick` ticks have run.
    pub fn time_at(&self, tick: u64) -> ShipTime {
        time_at(&self.defs().day, tick)
    }

    /// The hours each of the player's people keeps, in the roster's order.
    pub fn schedules(&self) -> Vec<ScheduleRow> {
        let day = &self.defs().day;
        let row = |r: super::RosterEntry| {
            let kept = self.ecs.get::<Schedule>(r.who);
            let hours = kept.map_or([Slot::Work; HOURS], |s| s.0);
            ScheduleRow {
                id: r.id,
                name: r.name,
                hours,
                shift: day.shifts.iter().position(|s| day.hours_of(s) == hours),
            }
        };
        self.roster().into_iter().map(row).collect()
    }
}
