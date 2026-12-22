//! What a shot comes from: a gun someone holds, or a turret. Shots in
//! flight and their traces name it, and look up what they do through it.

use serde::{Deserialize, Serialize};

use crate::game::defs::{Defs, ShotDef};

/// What fired a shot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Weapon {
    /// A gun of this item kind.
    Gun(u16),
    /// A laser turret ([`crate::game::turrets`]).
    LaserTurret,
}

impl Weapon {
    /// The shot it fires; `None` for an item kind that is no gun.
    pub fn shot(self, defs: &Defs) -> Option<&ShotDef> {
        match self {
            Weapon::Gun(item) => defs.item(item)?.gun.as_ref().map(|g| &g.shot),
            Weapon::LaserTurret => Some(&defs.turret().shot),
        }
    }
}
