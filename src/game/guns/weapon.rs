//! What a shot comes from: a gun someone holds, a turret, or nobody. Shots in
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
    /// None: a stone from space ([`crate::game::meteoroids`]).
    Meteoroid,
}

impl Weapon {
    /// The shot it fires; `None` for an item kind that is no gun.
    pub fn shot(self, defs: &Defs) -> Option<&ShotDef> {
        match self {
            Weapon::Gun(item) => defs.item(item)?.gun.as_ref().map(|g| &g.shot),
            Weapon::LaserTurret => Some(&defs.turret().shot),
            Weapon::Meteoroid => None,
        }
    }

    /// Whether what it fires is one of several pellets that left at once.
    pub fn scatters(self, defs: &Defs) -> bool {
        match self {
            Weapon::Gun(item) => {
                let gun = defs.item(item).and_then(|d| d.gun.as_ref());
                gun.is_some_and(|g| g.pellets > 1)
            }
            Weapon::LaserTurret | Weapon::Meteoroid => false,
        }
    }
}
