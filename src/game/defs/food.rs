//! What eating a food does (`items.ron`'s `food`), and how people go hungry
//! (`medical.ron`'s `hunger`). Hunger is counted in seconds since full.

use serde::{Deserialize, Serialize};

use super::Defs;

/// What eating one of a food does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoodDef {
    /// The seconds of hunger it takes off.
    pub feeds: u32,
    /// Ticks it takes to eat.
    pub ticks: u16,
    /// How good it is: people eat the best there is first (default 0).
    #[serde(default)]
    pub taste: u8,
    /// What it does for a while, and for how many seconds (default
    /// nothing).
    #[serde(default)]
    pub boost: Option<(Boost, u32)>,
}

/// What a good meal does for a while. The numbers are [`HungerDef`]'s.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Boost {
    /// Works faster.
    Energy,
    /// Cuts and burns heal by themselves.
    Mending,
    /// Aims better.
    Steady,
}

/// How hunger grows and what it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HungerDef {
    /// Ticks to a second of hunger.
    pub every: u16,
    /// Below this nobody can eat: they are full.
    pub full_below: u32,
    /// From here they want to eat.
    pub hungry: u32,
    /// From here they are weak: slower to walk and to work.
    pub weak: u32,
    /// From here they starve. It grows no further.
    pub starving: u32,
    /// Extra ticks each step takes the weak.
    pub weak_step_ticks: u16,
    /// How well the weak work, in percent.
    pub weak_work_pct: u32,
    /// Starvation a second while starving, in hundredths of a point.
    pub starve: u32,
    /// Starvation that wears off a second when no longer weak.
    pub recover: u32,
    /// Starvation a meal takes away at once.
    pub relief: u32,
    /// Below this much food for each of the player's people (in seconds of
    /// hunger it would take off) the player is warned.
    pub low_per_head: u32,
    /// How well those with [`Boost::Energy`] work, in percent.
    pub energy_work_pct: u32,
    /// How well those with [`Boost::Steady`] aim, in percent.
    pub steady_aim_pct: u32,
    /// What [`Boost::Mending`] heals of cuts and of burns a second.
    pub mends: u32,
}

impl Defs {
    /// Check the items' `food` and `medical.ron`'s `hunger`.
    pub(super) fn validate_food(&self) -> Result<(), String> {
        for item in &self.items {
            if item.food.as_ref().is_some_and(|f| f.feeds == 0) {
                return Err(format!("items.ron: {} feeds nobody", item.name));
            }
        }
        let h = &self.medical.hunger;
        let rising = [h.full_below, h.hungry, h.weak, h.starving];
        if h.every == 0 || !rising.is_sorted_by(|a, b| a < b) {
            return Err("medical.ron: hunger's stages must rise".to_string());
        }
        Ok(())
    }
}
