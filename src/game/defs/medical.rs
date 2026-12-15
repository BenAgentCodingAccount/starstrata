//! The body's numbers (`medical.ron`): its parts and organs, the stages
//! from hurt to dead, breathing, exposure, organ effects and healing
//! (`docs/design/medical.md`).
//!
//! Damage and health are in hundredths of a point (100 points of health is
//! 10000), so slow rates stay whole numbers per tick.

use serde::{Deserialize, Serialize};

use super::Defs;
use crate::game::medical::{BodyPart, Organ};

/// One body part's numbers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartDef {
    pub part: BodyPart,
    /// Its name in words ("left arm").
    pub name: String,
    /// Most brute plus burn it takes; more is lost.
    pub max_damage: u32,
}

/// One organ's numbers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrganDef {
    pub organ: Organ,
    /// Its name in words.
    pub name: String,
    /// The part it sits in.
    pub part: BodyPart,
    /// The damage at which it fails.
    pub max_damage: u32,
}

/// Breathing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BreathingDef {
    /// Oxygen's share of air, in thousandths.
    pub oxygen_permille: u32,
    /// Least oxygen pressure, in pascals, a breath needs.
    pub min_oxygen_pa: u32,
    /// Suffocation each tick without a good breath.
    pub suffocate_per_tick: u32,
    /// Suffocation healed each tick of good breaths.
    pub recover_per_tick: u32,
    /// Gas taken from a tank each tick on internals.
    pub breath_amount: u32,
}

/// Low pressure.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VacuumDef {
    /// Below this pressure, in pascals, an unsealed body takes brute.
    pub below_pa: u64,
    /// Brute each tick, spread over every part.
    pub brute_per_tick: u32,
}

/// Natural healing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealDef {
    /// A part with less brute (or burn) than this heals on its own.
    pub light_below: u32,
    /// Healed each tick, of brute and of burn, on such a part.
    pub per_tick: u32,
    /// The same while lying in a bed.
    pub bed_per_tick: u32,
}

/// Stamina.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StaminaDef {
    /// At this much stamina damage you are knocked down.
    pub max: u32,
    /// Ticks a knockdown lasts.
    pub knockdown_ticks: u16,
    /// Stamina damage recovered each tick.
    pub regen_per_tick: u32,
}

/// An organ hurt by a whole-body damage: from `from`, `per_tick` each tick.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrganStrainDef {
    pub from: u32,
    pub per_tick: u32,
}

/// Heavy brute spilling onto a part's organs: brute landing past `from` on
/// the part also hurts each organ in it by `permille` thousandths of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpillDef {
    pub from: u32,
    pub permille: u32,
}

/// Every number of the body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MedicalDef {
    /// Full health. Health is this less every part's brute and burn, toxin
    /// and suffocation; at 0 or below you are critical.
    pub health: u32,
    /// At or below this health you die.
    pub dead_at: i32,
    /// One entry per body part.
    pub parts: Vec<PartDef>,
    /// One entry per organ.
    pub organs: Vec<OrganDef>,
    /// `(from damage, extra ticks per step)`, rising: hurt bodies walk
    /// slower (the highest tier reached counts).
    pub slow: Vec<(u32, u16)>,
    /// Suffocation each tick while critical.
    pub critical_oxy_per_tick: u32,
    /// Most toxin and most suffocation a body holds.
    pub max_whole_body: u32,
    pub stamina: StaminaDef,
    pub breathing: BreathingDef,
    pub vacuum: VacuumDef,
    /// `(below temperature in hundredths of a kelvin, burn per tick)`,
    /// falling: the coldest tier reached counts.
    pub cold: Vec<(u32, u32)>,
    /// `(above temperature, burn per tick)`, rising: the hottest counts.
    pub heat: Vec<(u32, u32)>,
    /// Brute to each leg for a fall of one level.
    pub fall_brute_per_leg: u32,
    pub spill: SpillDef,
    /// Suffocation hurting the brain.
    pub brain_oxy: OrganStrainDef,
    /// Toxin hurting the liver.
    pub liver_toxin: OrganStrainDef,
    /// Toxin a healthy liver clears each tick (less as it is hurt).
    pub toxin_clear_per_tick: u32,
    /// Suffocation each tick while the heart has failed.
    pub heart_failure_oxy_per_tick: u32,
    pub heal: HealDef,
}

impl MedicalDef {
    /// The numbers of `part`.
    pub fn part(&self, part: BodyPart) -> &PartDef {
        self.parts
            .iter()
            .find(|d| d.part == part)
            .expect("validated definitions cover every part")
    }

    /// The numbers of `organ`.
    pub fn organ(&self, organ: Organ) -> &OrganDef {
        self.organs
            .iter()
            .find(|d| d.organ == organ)
            .expect("validated definitions cover every organ")
    }

    /// Extra ticks per step for `damage` (0 below the first tier).
    pub fn slow_ticks(&self, damage: u32) -> u16 {
        self.slow
            .iter()
            .take_while(|(from, _)| damage >= *from)
            .last()
            .map_or(0, |&(_, ticks)| ticks)
    }

    /// Burn each tick at `temperature` (hundredths of a kelvin), before
    /// protection.
    pub fn temperature_burn(&self, temperature: u32) -> u32 {
        let cold = self
            .cold
            .iter()
            .take_while(|(below, _)| temperature < *below);
        let heat = self
            .heat
            .iter()
            .take_while(|(above, _)| temperature > *above);
        cold.chain(heat).last().map_or(0, |&(_, burn)| burn)
    }
}

impl Defs {
    /// Check `medical.ron`: one entry per part and per organ, damage limits
    /// above 0, death below critical, and tiers in order.
    pub(super) fn validate_medical(&self) -> Result<(), String> {
        let m = &self.medical;
        for part in BodyPart::ALL {
            match m.parts.iter().filter(|d| d.part == part).count() {
                1 => {}
                n => return Err(format!("medical.ron: {part:?} has {n} entries, needs 1")),
            }
        }
        for organ in Organ::ALL {
            match m.organs.iter().filter(|d| d.organ == organ).count() {
                1 => {}
                n => return Err(format!("medical.ron: {organ:?} has {n} entries, needs 1")),
            }
        }
        let limits = m.parts.iter().map(|p| p.max_damage);
        if limits
            .chain(m.organs.iter().map(|o| o.max_damage))
            .any(|d| d == 0)
            || m.health == 0
            || m.stamina.max == 0
        {
            return Err("medical.ron: health and damage limits must be above 0".to_string());
        }
        if m.dead_at >= 0 {
            return Err("medical.ron: dead_at must be below 0 (critical)".to_string());
        }
        let rising = |t: &[(u32, u32)]| t.windows(2).all(|w| w[0].0 < w[1].0);
        let falling = m.cold.windows(2).all(|w| w[0].0 > w[1].0);
        let slow_rising = m
            .slow
            .windows(2)
            .all(|w| w[0].0 < w[1].0 && w[0].1 < w[1].1);
        if !rising(&m.heat) || !falling || !slow_rising {
            return Err(
                "medical.ron: slow and heat tiers must rise, cold tiers must fall".to_string(),
            );
        }
        Ok(())
    }
}
