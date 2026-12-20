//! What worn gear does against attacks (`items.ron`'s `armor`,
//! `docs/design/projectiles.md`, decision 12). The rule that uses it is
//! [`crate::game::medical::armor`].

use serde::{Deserialize, Serialize};

use super::Defs;
use crate::game::medical::{BodyPart, DamageKind};

/// An item's armour while worn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArmorDef {
    /// The body parts it covers.
    pub covers: Vec<BodyPart>,
    /// What it does against each damage kind; a kind not named passes
    /// through whole.
    pub against: Vec<ArmorRating>,
}

/// What armour does against one damage kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArmorRating {
    /// The damage kind.
    pub kind: DamageKind,
    /// A hit of at most this many points is stopped outright.
    pub threshold: u32,
    /// Percent taken off a hit past the threshold, 0 to 100.
    pub pct: u32,
}

impl ArmorDef {
    /// What it does against `kind` landing on `part`, if anything.
    pub fn rating(&self, part: BodyPart, kind: DamageKind) -> Option<ArmorRating> {
        if !self.covers.contains(&part) {
            return None;
        }
        self.against.iter().copied().find(|r| r.kind == kind)
    }
}

impl Defs {
    /// Check every item's armour: it can be worn, covers something, and
    /// names each damage kind once at 0 to 100 percent.
    pub(super) fn validate_armor(&self) -> Result<(), String> {
        for def in &self.items {
            let Some(armor) = &def.armor else { continue };
            let bad = |why: &str| Err(format!("items.ron: {} armor {why}", def.name));
            if def.slots.is_empty() {
                return bad("needs a worn slot");
            }
            if armor.covers.is_empty() || armor.against.is_empty() {
                return bad("must cover a part against something");
            }
            for (i, r) in armor.against.iter().enumerate() {
                if r.pct > 100 || armor.against[..i].iter().any(|o| o.kind == r.kind) {
                    return bad("names each damage kind once, at 0 to 100 percent");
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The built-in defs with the Armour Vest changed by `change`.
    fn check(change: impl FnOnce(&mut super::super::ItemDef)) -> Result<(), String> {
        let mut defs = Defs::builtin().clone();
        let vest = (defs.items.iter_mut())
            .find(|d| d.name == "Armour Vest")
            .unwrap();
        change(vest);
        defs.validate_armor()
    }

    #[test]
    fn bad_armor_is_refused() {
        assert!(check(|_| ()).is_ok());
        assert!(check(|d| d.slots.clear()).is_err());
        assert!(check(|d| d.armor.as_mut().unwrap().covers.clear()).is_err());
        assert!(check(|d| d.armor.as_mut().unwrap().against[0].pct = 101).is_err());
        assert!(check(|d| {
            let a = d.armor.as_mut().unwrap();
            a.against.push(a.against[0]);
        })
        .is_err());
    }
}
