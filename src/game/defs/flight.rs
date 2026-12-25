//! Engines and what ships weigh (`flight.ron`, [`crate::game::thrust`]).

use serde::{Deserialize, Serialize};

use super::Defs;
use crate::game::world::TileKind;

/// `flight.ron`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlightDef {
    pub engine_thrust: u32,
    pub weights: Vec<(TileKind, u32)>,
    pub other_weight: u32,
    pub ship_size: u16,
    pub ship_names: Vec<String>,
}

impl FlightDef {
    /// What one tile of `kind` weighs.
    pub fn weight(&self, kind: TileKind) -> u32 {
        if matches!(kind, TileKind::Space | TileKind::Open) {
            return 0;
        }
        let own = self.weights.iter().find(|(k, _)| *k == kind);
        own.map_or(self.other_weight, |&(_, weight)| weight)
    }
}

impl Defs {
    /// `flight.ron` makes sense.
    pub(super) fn validate_flight(&self) -> Result<(), String> {
        let def = &self.flight;
        if def.engine_thrust == 0 {
            return Err("flight.ron: engine_thrust above 0".into());
        }
        if !(7..=120).contains(&def.ship_size) {
            return Err("flight.ron: ship_size from 7 to 120".into());
        }
        let twice = |(i, (kind, _)): (usize, &(TileKind, u32))| {
            def.weights[..i].iter().any(|(k, _)| k == kind)
        };
        if def.weights.iter().enumerate().any(twice) {
            return Err("flight.ron: a tile kind has two weights".into());
        }
        Ok(())
    }
}
