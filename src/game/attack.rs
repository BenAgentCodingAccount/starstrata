//! One hit of an attack, whatever it lands on: a tile
//! ([`crate::game::structure_damage`]) or a body
//! ([`crate::game::medical::armor`]).

use crate::game::medical::{sever::Sever, DamageKind};

/// One hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Attack {
    /// Damage it does, in whole points (a body holds 100 of health).
    pub damage: u32,
    /// What kind of damage.
    pub kind: DamageKind,
    /// Percent its damage counts for against structures (100 is as it
    /// is; a breaching round or a circular saw is far above).
    pub demolition_pct: u32,
    /// Whether it can take a badly hurt limb off.
    pub sever: Option<Sever>,
}

impl Attack {
    /// `damage` of `kind`, at plain demolition (100 percent).
    pub const fn new(damage: u32, kind: DamageKind) -> Self {
        Self {
            damage,
            kind,
            demolition_pct: 100,
            sever: None,
        }
    }
}
