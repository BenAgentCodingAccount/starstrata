//! Mood's numbers (`mood.ron`): what each cause adds or takes away, and
//! what good and bad mood do. The rules are [`crate::game::mood`]'s.

use serde::{Deserialize, Serialize};

use super::Defs;
use crate::game::world::TileKind;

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
    Tired,
    WornOut,
    Bored,
    Amused,
    RawMeal,
    PlainMeal,
    FineMeal,
    CrewmateDied,
    Raided,
    RaidBeaten,
    Joined,
    LetOut,
    TalkedDown,
    SleptOnFloor,
    /// Ordered or possessed out of their sleep, short of it.
    WokenEarly,
    LaidToRest,
    Harvested,
}

impl Cause {
    pub const ALL: [Cause; 28] = [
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
        Self::Tired,
        Self::WornOut,
        Self::Bored,
        Self::Amused,
        Self::RawMeal,
        Self::PlainMeal,
        Self::FineMeal,
        Self::CrewmateDied,
        Self::Raided,
        Self::RaidBeaten,
        Self::Joined,
        Self::LetOut,
        Self::TalkedDown,
        Self::SleptOnFloor,
        Self::WokenEarly,
        Self::LaidToRest,
        Self::Harvested,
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

/// What someone who breaks down does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BreakKind {
    /// Refuses to work, and keeps to their quarters.
    Refuse,
    /// Eats and eats.
    Binge,
    /// Smashes furniture and machines. Rare.
    Smash,
}

/// One kind of breakdown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BreakKindDef {
    pub kind: BreakKind,
    pub weight: u32,
    /// The least and most seconds it lasts.
    pub secs: (u32, u32),
    /// What they do, after "Broke down: ".
    pub words: String,
}

/// When people break down, how, and talking them down: see `mood.ron`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BreakdownDef {
    pub below: u8,
    pub warn_secs: u32,
    pub risk_permille: u32,
    pub kinds: Vec<BreakKindDef>,
    pub smashes: Vec<TileKind>,
    pub smash_ticks: u16,
    pub smash_blow: u32,
    pub talk_ticks: u16,
    pub talk_odds_pct: u32,
    pub talk_wait_secs: u32,
}

impl BreakdownDef {
    /// The rules of `kind`.
    pub fn kind(&self, kind: BreakKind) -> &BreakKindDef {
        let mut all = self.kinds.iter();
        all.find(|k| k.kind == kind)
            .expect("validated definitions cover every breakdown")
    }

    fn is_sound(&self) -> bool {
        let kinds = [BreakKind::Refuse, BreakKind::Binge, BreakKind::Smash];
        let once = |k| self.kinds.iter().filter(|d| d.kind == k).count() == 1;
        let lasts = |d: &BreakKindDef| 0 < d.secs.0 && d.secs.0 <= d.secs.1;
        kinds.into_iter().all(once)
            && self.kinds.iter().all(lasts)
            && self.kinds.iter().any(|d| d.weight > 0)
            && self.smash_ticks > 0
            && self.talk_ticks > 0
            && self.talk_odds_pct <= 100
    }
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
    pub breakdown: BreakdownDef,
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
        if !m.breakdown.is_sound() || m.breakdown.below > m.bad_below {
            return Err("mood.ron: breakdown makes no sense".to_string());
        }
        let rising = m.bad_below <= m.base && m.base < m.good_from && m.good_from <= 100;
        if m.every == 0 || m.drift == 0 || !rising {
            return Err("mood.ron: every, drift or the levels make no sense".to_string());
        }
        Ok(())
    }
}
