//! Items that hurt (`items.ron`): what a sharp one does to whoever handles
//! or steps on it ([`crate::game::medical::cuts`]), hitting with one
//! ([`crate::game::melee`]), and the numbers for throwing one, which nothing
//! reads yet (`docs/design/damage-and-materials.md`, decision 6).

use serde::{Deserialize, Serialize};

use crate::game::medical::DamageKind;

/// A sharp item: it cuts a bare hand that takes it and a bare foot that
/// steps on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharpDef {
    /// Brute it does, in an attack's points.
    pub damage: u32,
    /// The bleed it opens, in hundredths of a unit a tick: even a small cut
    /// bleeds.
    pub bleed: u32,
}

/// Hitting someone with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeleeDef {
    /// Damage a hit does, in an attack's points.
    pub damage: u32,
    /// What kind.
    pub kind: DamageKind,
    /// Ticks from one blow to the next.
    pub ticks: u16,
    /// How often, in percent, a hit also cuts its user's bare hand.
    /// Default 0.
    #[serde(default)]
    pub cuts_user_pct: u32,
}

/// Throwing it at someone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThrownDef {
    /// Damage it does where it lands, in an attack's points.
    pub damage: u32,
    /// What kind.
    pub kind: DamageKind,
}
