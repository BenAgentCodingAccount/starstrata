//! Encumbrance (`encumbrance.ron`): how carried mass slows a character
//! down, and the most it can carry (`docs/design/inventory-equipment.md`,
//! decision 5).

use serde::{Deserialize, Serialize};

use super::Defs;

/// The carrying limits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncumbranceDef {
    /// Up to this mass, in grams, nothing slows down.
    pub soft_g: u32,
    /// Nothing may push the carried mass, in grams, past this.
    pub hard_g: u32,
    /// `(from mass_g, extra ticks per step)`, rising: carrying at least
    /// `from` grams adds that many ticks to each step (the highest tier
    /// reached counts).
    pub tiers: Vec<(u32, u32)>,
}

impl Defs {
    /// Extra ticks per step for carrying `mass_g` grams (0 up to the soft
    /// limit).
    pub fn extra_step_ticks(&self, mass_g: u32) -> u32 {
        let e = &self.encumbrance;
        if mass_g <= e.soft_g {
            return 0;
        }
        e.tiers
            .iter()
            .take_while(|(from, _)| mass_g >= *from)
            .last()
            .map_or(0, |&(_, ticks)| ticks)
    }

    /// Check `encumbrance.ron`: the soft limit is below the hard one, tiers
    /// rise in mass and in ticks, and start at or above the soft limit.
    pub(super) fn validate_encumbrance(&self) -> Result<(), String> {
        let e = &self.encumbrance;
        if e.soft_g >= e.hard_g {
            return Err("encumbrance.ron: soft_g must be below hard_g".to_string());
        }
        let rising = e
            .tiers
            .windows(2)
            .all(|w| w[0].0 < w[1].0 && w[0].1 < w[1].1);
        let above_soft = e.tiers.first().is_none_or(|&(from, _)| from >= e.soft_g);
        if !rising || !above_soft {
            return Err(
                "encumbrance.ron: tiers must rise in mass and ticks, from soft_g up".to_string(),
            );
        }
        Ok(())
    }
}
