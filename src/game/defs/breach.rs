//! What a breaching charge does (`items.ron` `charge`,
//! [`crate::game::breach`]).

use serde::{Deserialize, Serialize};

use super::ExplosionDef;
use crate::game::atmosphere::Gas;

/// A charge that sticks to a wall and blows through it, away from whoever
/// planted it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChargeDef {
    /// How long it beeps before it goes off, in ticks.
    pub fuse_ticks: u16,
    /// What it does to the tile it sticks to: brute damage, and the percent
    /// that counts for against structures.
    pub breach: (u32, u32),
    /// The blast on the far side.
    pub blast: ExplosionDef,
    /// What it blows in there.
    pub gas: HotGas,
}

/// Gas let out all at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotGas {
    pub gas: Gas,
    /// How much, in the atmosphere's units: a tile of plain air has 1000000.
    pub amount: u32,
    /// How hot, in hundredths of a kelvin.
    pub temperature: u32,
}
