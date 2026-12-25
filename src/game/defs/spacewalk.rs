//! Crew working outside in a suit (`spacewalk.ron`,
//! [`crate::game::jobs::outside`]).

use serde::{Deserialize, Serialize};

use super::Defs;

/// `spacewalk.ron`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpacewalkDef {
    pub suit: u16,
    pub helmet: u16,
    pub tank: u16,
    pub out_at_most: usize,
    pub cycle_ticks: u16,
    pub set_out_percent: u32,
    pub turn_back_percent: u32,
    pub look_ticks: u64,
}

impl Defs {
    /// `spacewalk.ron` makes sense.
    pub(super) fn validate_spacewalk(&self) -> Result<(), String> {
        let def = &self.spacewalk;
        let seals = |kind| self.item(kind).is_some_and(|d| d.protection.seals);
        if !seals(def.suit) || !seals(def.helmet) {
            return Err("spacewalk.ron: the suit and helmet must seal".into());
        }
        if self.item(def.tank).is_none_or(|d| d.gas_capacity == 0) {
            return Err("spacewalk.ron: the tank must hold gas".into());
        }
        if def.look_ticks == 0 {
            return Err("spacewalk.ron: look_ticks above 0".into());
        }
        if def.set_out_percent > 100 || def.turn_back_percent >= def.set_out_percent {
            return Err("spacewalk.ron: turn_back_percent below set_out_percent".into());
        }
        Ok(())
    }
}
