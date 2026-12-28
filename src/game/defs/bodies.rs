//! What is done with the dead, and how things fly off into space
//! (`bodies.ron`). The rules are [`crate::game::remains`]'s.

use serde::{Deserialize, Serialize};

use crate::game::equipment::EquipSlot;

/// The numbers: see `bodies.ron`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BodiesDef {
    pub drawers: u8,
    pub shut_after: u16,
    pub prepare_ticks: u32,
    pub prepare_within: u16,
    pub kept: Vec<EquipSlot>,
    pub look_ticks: u32,
    pub again_after: u32,
    pub burn_ticks: u16,
    pub burn_co2: u32,
    pub burn_heat: u32,
    pub eject_after: u16,
    pub puff: u32,
    pub fling_speed: i64,
    pub fling_spin: i16,
    pub sinks_to: u8,
}

impl BodiesDef {
    /// What is wrong with it, if anything.
    pub fn fault(&self) -> Option<&'static str> {
        if self.drawers == 0 || self.look_ticks == 0 || self.fling_speed <= 0 {
            return Some("drawers, look_ticks and fling_speed are at least 1");
        }
        (self.sinks_to > 100).then_some("sinks_to is a percentage")
    }
}
