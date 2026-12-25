//! Pipes, tanks and pumps in numbers (`pipes.ron`, [`crate::game::pipes`]).

use serde::{Deserialize, Serialize};

use super::Defs;

/// `pipes.ron`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PipesDef {
    /// Of one tile of pipe, in thousandths of a tile of air.
    pub pipe_volume: u32,
    /// Of a gas tank.
    pub tank_volume: u32,
    /// The most gas a pump moves in a tick.
    pub pump_per_tick: u32,
    /// What a new pump fills to.
    pub pump_kpa: u32,
    /// The most one can be set to.
    pub most_kpa: u32,
    /// How far its buttons set it.
    pub step_kpa: u32,
}

impl Defs {
    /// `pipes.ron`: everything holds and moves something.
    pub(super) fn validate_pipes(&self) -> Result<(), String> {
        let def = &self.pipes;
        let some = [
            def.pipe_volume,
            def.tank_volume,
            def.pump_per_tick,
            def.step_kpa,
        ];
        if some.contains(&0) || def.pump_kpa > def.most_kpa {
            return Err(
                "pipes.ron: volumes, pumps and steps above 0, pump_kpa within most_kpa".into(),
            );
        }
        Ok(())
    }
}
