//! The body's numbers (`medical.ron`): its parts and organs, the stages
//! from hurt to dead, breathing, exposure, organ effects and healing
//! (`docs/design/medical.md`).
//!
//! Damage and health are in hundredths of a point (100 points of health is
//! 10000), so slow rates stay whole numbers per tick.

use serde::{Deserialize, Serialize};

use super::Defs;
use crate::game::medical::{
    sever::SeverDef, sockets::AbilitiesDef, BloodType, BodyPart, Organ, Reagent,
};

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
    /// Least oxygen pressure, in pascals, a breath needs.
    pub min_oxygen_pa: u32,
    /// Suffocation each tick without a good breath.
    pub suffocate_per_tick: u32,
    /// Suffocation healed each tick of good breaths.
    pub recover_per_tick: u32,
    /// Gas taken from a tank each tick on internals.
    pub breath_amount: u32,
    /// Every this many ticks a living body of the player's breathes out: `exhale_amount`
    /// of the oxygen on its tile becomes carbon dioxide (on internals, the
    /// tank gives the oxygen and only the carbon dioxide goes to the tile).
    pub exhale_every: u32,
    /// Oxygen turned into carbon dioxide each time a body breathes out.
    pub exhale_amount: u32,
    /// Too much carbon dioxide: `(pascals, suffocation per tick)`, rising.
    /// From the first tier's pressure on, a breath is no good for
    /// recovering and the highest tier reached adds its suffocation.
    pub hypercapnia: Vec<(u32, u32)>,
}

impl BreathingDef {
    /// Suffocation each tick from `co2_pa` of carbon dioxide: the highest
    /// tier reached, 0 below them all.
    pub fn hypercapnia_per_tick(&self, co2_pa: u64) -> u32 {
        self.hypercapnia
            .iter()
            .rev()
            .find(|&&(from, _)| co2_pa >= u64::from(from))
            .map_or(0, |&(_, per_tick)| per_tick)
    }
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
    /// The same while lying in a bunk.
    pub bed_per_tick: u32,
    /// The same while lying in a medical bed.
    pub medical_bed_per_tick: u32,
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

/// Blood, in hundredths of a unit (tg's units: a body holds 560).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BloodDef {
    /// A whole body's blood.
    pub normal: u32,
    /// Below this the body looks pale.
    pub pale_below: u32,
    /// `(below volume, suffocation per tick)`, falling: the lowest tier
    /// reached counts.
    pub low: Vec<(u32, u32)>,
    /// Below this the body dies.
    pub dead_below: u32,
    /// Blood made back each tick while nothing bleeds.
    pub regen_per_tick: u32,
    /// `(type, how many in a thousand people have it)`, adding up to 1000.
    pub types: Vec<(BloodType, u32)>,
}

/// Bleeding, in hundredths of a unit of blood per tick.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BleedDef {
    /// Brute landing past this on a part opens a bleed there.
    pub from: u32,
    /// The bleed gains this many thousandths of that brute.
    pub permille: u32,
    /// The fastest one part bleeds.
    pub max_per_part: u32,
    /// A bleed slower than this clots on its own...
    pub clot_below: u32,
    /// ...by 1 every this many ticks.
    pub clot_every: u32,
}

/// The reaction to blood of the wrong type: while it is in the
/// bloodstream it does toxin and hurts the liver and heart, in thousandths
/// of the wrong blood each tick, and clears at `clear_per_tick`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReactionDef {
    pub toxin_permille: u32,
    pub organ_permille: u32,
    pub clear_per_tick: u32,
}

/// IV drips: what flows from a hung bag into the patient each tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct IvDef {
    /// Blood from a blood bag, in hundredths of a unit.
    pub blood_per_tick: u32,
    /// Reagents from a bottle (all of them together), in hundredths.
    pub reagents_per_tick: u32,
}

/// The sleeper: the reagents it injects, a dose of each at a time, never
/// past `most` of one in the occupant's blood (hundredths of a unit).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SleeperDef {
    pub reagents: Vec<Reagent>,
    pub dose: u32,
    pub most: u32,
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
    /// Reagents a swallowed pill moves from the stomach into the blood
    /// each tick, of each reagent.
    pub absorb_per_tick: u32,
    /// Treating yourself takes this many thousandths of the time treating
    /// someone else does.
    pub self_treat_permille: u32,
    /// Extra ticks each step waits while lying down (crawling).
    pub lying_step_ticks: u16,
    /// What organs and limbs come to together.
    pub abilities: AbilitiesDef,
    /// Losing a limb.
    pub sever: SeverDef,
    /// How people go hungry.
    pub hunger: super::HungerDef,
    pub blood: BloodDef,
    pub bleed: BleedDef,
    pub reaction: ReactionDef,
    pub iv: IvDef,
    pub sleeper: SleeperDef,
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

    /// Suffocation each tick at blood `volume` (0 while not low).
    pub fn low_blood_oxy(&self, volume: u32) -> u32 {
        let low = self
            .blood
            .low
            .iter()
            .take_while(|(below, _)| volume < *below);
        low.last().map_or(0, |&(_, oxy)| oxy)
    }

    /// The blood type the thousandth `roll` (0 to 999) of people has.
    pub fn blood_type_at(&self, roll: u32) -> BloodType {
        let mut left = roll;
        for &(kind, share) in &self.blood.types {
            if left < share {
                return kind;
            }
            left -= share;
        }
        self.blood.types.last().map_or(BloodType::OPos, |t| t.0)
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
        for limb in Organ::ALL {
            let Some(part) = limb.limb() else { continue };
            let own = m.organ(limb);
            if own.part != part || own.max_damage != m.part(part).max_damage {
                return Err(format!(
                    "medical.ron: {limb:?} is its own part, just as big"
                ));
            }
        }
        if !m.abilities.is_valid() || m.sever.hurt_from > 1000 {
            return Err("medical.ron: abilities and sever's hurt_from go to 1000".into());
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
        if m.sleeper.reagents.is_empty() || m.sleeper.dose == 0 || m.sleeper.most == 0 {
            return Err(
                "medical.ron: the sleeper gives some reagent, in doses above 0".to_string(),
            );
        }
        let shares: u32 = m.blood.types.iter().map(|t| t.1).sum();
        let types_once = BloodType::ALL
            .iter()
            .all(|t| m.blood.types.iter().filter(|(k, _)| k == t).count() == 1);
        if shares != 1000 || !types_once {
            return Err(
                "medical.ron: blood types list each type once, adding up to 1000".to_string(),
            );
        }
        let low_falls = m.blood.low.windows(2).all(|w| w[0].0 > w[1].0);
        if !low_falls || m.blood.dead_below >= m.blood.normal || m.bleed.clot_every == 0 {
            return Err(
                "medical.ron: blood tiers must fall, death come below normal, clot_every above 0"
                    .to_string(),
            );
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
