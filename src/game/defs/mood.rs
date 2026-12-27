//! Mood's numbers (`mood.ron`): what each cause adds or takes away, and
//! what good and bad mood do. The rules are [`crate::game::mood`]'s.

use serde::{Deserialize, Serialize};

use super::Defs;

/// Something that weighs on or lifts someone's mood.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Cause {
    Hungry,
    Weak,
    Starving,
    Pain,
    BadPain,
    Dark,
    BadAir,
    Cold,
    Hot,
    Fire,
    Body,
    RawMeal,
    PlainMeal,
    FineMeal,
    CrewmateDied,
    Raided,
    RaidBeaten,
    Joined,
}

impl Cause {
    pub const ALL: [Cause; 18] = [
        Self::Hungry,
        Self::Weak,
        Self::Starving,
        Self::Pain,
        Self::BadPain,
        Self::Dark,
        Self::BadAir,
        Self::Cold,
        Self::Hot,
        Self::Fire,
        Self::Body,
        Self::RawMeal,
        Self::PlainMeal,
        Self::FineMeal,
        Self::CrewmateDied,
        Self::Raided,
        Self::RaidBeaten,
        Self::Joined,
    ];

    /// Whether it is about the last meal: only one of these at a time.
    pub fn is_meal(self) -> bool {
        matches!(self, Self::RawMeal | Self::PlainMeal | Self::FineMeal)
    }

    /// Whether it is remembered, rather than so for as long as it is so.
    pub fn is_remembered(self) -> bool {
        self >= Self::RawMeal
    }
}

/// What one cause does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThoughtDef {
    pub cause: Cause,
    pub points: i32,
    /// What the window calls it.
    pub words: String,
    /// How many seconds it is remembered.
    #[serde(default)]
    pub secs: u32,
    /// Whether it counts once for each time it happened.
    #[serde(default)]
    pub stacks: bool,
}

/// Mood's rules: see `mood.ron`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoodDef {
    pub every: u16,
    pub base: u8,
    pub drift: u32,
    pub good_from: u8,
    pub good_work_pct: u32,
    pub bad_below: u8,
    pub bad_work_pct: u32,
    pub near: u16,
    pub cold_below: u32,
    pub hot_above: u32,
    pub thoughts: Vec<ThoughtDef>,
}

impl MoodDef {
    /// What `cause` does.
    pub fn thought(&self, cause: Cause) -> &ThoughtDef {
        let mut all = self.thoughts.iter();
        all.find(|t| t.cause == cause)
            .expect("validated definitions cover every cause")
    }
}

impl Defs {
    /// Check `mood.ron`: every cause once, remembered ones for a time.
    pub(super) fn validate_mood(&self) -> Result<(), String> {
        let m = &self.mood;
        for cause in Cause::ALL {
            let mut found = m.thoughts.iter().filter(|t| t.cause == cause);
            let (Some(one), None) = (found.next(), found.next()) else {
                return Err(format!("mood.ron: {cause:?} needs exactly 1 entry"));
            };
            if (one.secs > 0) != cause.is_remembered() {
                return Err(format!("mood.ron: {cause:?} has the wrong secs"));
            }
        }
        let rising = m.bad_below <= m.base && m.base < m.good_from && m.good_from <= 100;
        if m.every == 0 || m.drift == 0 || !rising {
            return Err("mood.ron: every, drift or the levels make no sense".to_string());
        }
        Ok(())
    }
}
