//! Crew working outside in a suit (`spacewalk.ron`,
//! [`crate::game::jobs::outside`]) and people drifting free
//! ([`crate::game::spacewalk::drift`]).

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
    pub push_off_hold_ticks: u16,
    /// In 1/65536 tiles a tick, as `rcs_impulse`.
    pub push_off_speed: i64,
    pub regrab_cooldown_ticks: u16,
    pub rcs_impulse: i64,
    pub face_travel_speed: i64,
    /// In 1/65536 turns a tick.
    pub rcs_turn_rate: i16,
    pub rcs_gas_cost: u32,
    pub sector_edge_tiles: i64,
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
        let tile = crate::game::grid::TRANSFORM_UNITS_PER_TILE;
        let speeds = [def.push_off_speed, def.rcs_impulse, def.face_travel_speed];
        if speeds.iter().any(|v| !(1..=tile).contains(v)) || def.rcs_turn_rate <= 0 {
            return Err("spacewalk.ron: speeds above 0, at most a tile a tick".into());
        }
        if def.regrab_cooldown_ticks == 0 || def.rcs_gas_cost == 0 {
            return Err("spacewalk.ron: regrab_cooldown_ticks and rcs_gas_cost above 0".into());
        }
        if !(1..=1_000_000).contains(&def.sector_edge_tiles) {
            return Err("spacewalk.ron: sector_edge_tiles from 1 to 1000000".into());
        }
        Ok(())
    }
}
