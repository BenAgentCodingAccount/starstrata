//! `signals.ron`: signal wires and what is on them.

use serde::{Deserialize, Serialize};

use super::Defs;

/// Numbers of [`crate::game::signals`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignalsDef {
    /// How long a button sends after a press.
    pub button_ticks: u32,
    /// How far off a sensor counts people.
    pub people_reach: u16,
    /// The largest number anything can be set to.
    pub most: i32,
}

impl Defs {
    /// Check `signals.ron`.
    pub(super) fn validate_signals(&self) -> Result<(), String> {
        let def = &self.signals;
        if def.button_ticks == 0 || def.most < 1 {
            return Err("signals.ron: button_ticks and most above 0".to_string());
        }
        Ok(())
    }
}
