//! What comes for the player, and how hard (`threats.ron`): all of it in one
//! file, since how hard the game is depends on these and nothing else.

use serde::{Deserialize, Serialize};

use super::Defs;

/// `threats.ron`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreatsDef {
    /// Raids (`crate::game::raid`).
    pub raid: RaidDef,
}

/// How raiders come.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RaidDef {
    /// How many come in one ship.
    pub people: u16,
    /// How far out their ship is first seen, in tiles.
    pub from_tiles: u16,
    /// How far it moves each tick, in 1/65536 tiles.
    pub speed: i64,
    /// Ticks they take to cut through a wall.
    pub cut_ticks: u16,
}

impl Defs {
    /// `threats.ron` makes sense.
    pub(super) fn validate_threats(&self) -> Result<(), String> {
        let raid = &self.threats.raid;
        if raid.people == 0 || raid.people > crate::game::raid::MOST || raid.speed <= 0 {
            return Err("threats.ron: raid: people from 1 to 7, speed above 0".into());
        }
        Ok(())
    }
}
