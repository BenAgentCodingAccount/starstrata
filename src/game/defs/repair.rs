//! What repairing costs (`repair.ron`); the rule is
//! [`crate::game::repair`].

use serde::{Deserialize, Serialize};

use super::Defs;
use crate::game::structure_damage::DamageStage;

/// Percent of a whole repair that mending each stage of damage costs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepairDef {
    /// Lightly damaged.
    pub light_pct: u32,
    /// Damaged.
    pub medium_pct: u32,
    /// Badly damaged.
    pub heavy_pct: u32,
}

impl RepairDef {
    /// The percent for `stage`.
    pub fn pct(&self, stage: DamageStage) -> u32 {
        match stage {
            DamageStage::Light => self.light_pct,
            DamageStage::Medium => self.medium_pct,
            DamageStage::Heavy => self.heavy_pct,
        }
    }
}

impl Defs {
    /// Check `repair.ron`: worse damage costs no less, and none costs more
    /// than mending a broken one.
    pub(super) fn validate_repair(&self) -> Result<(), String> {
        let r = &self.repair;
        if r.light_pct <= r.medium_pct && r.medium_pct <= r.heavy_pct && r.heavy_pct <= 100 {
            Ok(())
        } else {
            Err("repair.ron: percents must rise with the damage, to 100 at most".to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percents_must_rise_to_100_at_most() {
        let mut defs = Defs::builtin().clone();
        assert!(defs.validate_repair().is_ok());
        defs.repair.heavy_pct = 101;
        assert!(defs.validate_repair().is_err());
        defs.repair.heavy_pct = 10;
        assert!(defs.validate_repair().is_err());
    }
}
