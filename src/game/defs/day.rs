//! The ship's day (`day.ron`): its length and the shifts there are. The rules
//! are [`crate::game::clock`]'s.

use serde::{Deserialize, Serialize};

use super::Defs;

/// The hours of a day.
pub const HOURS: usize = 24;

/// What someone does with an hour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Slot {
    Sleep,
    Work,
    Free,
}

impl Slot {
    pub const ALL: [Slot; 3] = [Self::Sleep, Self::Work, Self::Free];
}

/// A schedule to give in one click.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShiftDef {
    pub name: String,
    /// The hour they get up at.
    pub wakes: u8,
}

/// The day's rules: see `day.ron`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DayDef {
    pub hour_ticks: u32,
    pub starts_at: u8,
    pub shifts: Vec<ShiftDef>,
    pub pattern: Vec<(Slot, u8)>,
}

impl DayDef {
    /// What each hour is for on `shift`, from midnight on.
    pub fn hours_of(&self, shift: &ShiftDef) -> [Slot; HOURS] {
        let mut hours = [Slot::Free; HOURS];
        let from_waking = self
            .pattern
            .iter()
            .flat_map(|&(slot, n)| std::iter::repeat_n(slot, usize::from(n)));
        for (i, slot) in from_waking.enumerate() {
            hours[(usize::from(shift.wakes) + i) % HOURS] = slot;
        }
        hours
    }
}

impl Defs {
    /// Check `day.ron`: a day of 24 hours, and a shift to give.
    pub(super) fn validate_day(&self) -> Result<(), String> {
        let d = &self.day;
        let long: usize = d.pattern.iter().map(|&(_, n)| usize::from(n)).sum();
        let hour = |h: u8| usize::from(h) < HOURS;
        let sound = d.hour_ticks > 0
            && long == HOURS
            && hour(d.starts_at)
            && !d.shifts.is_empty()
            && d.shifts.iter().all(|s| hour(s.wakes));
        match sound {
            true => Ok(()),
            false => Err("day.ron: a day needs 24 hours and a shift".to_string()),
        }
    }
}
