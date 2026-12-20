//! How hard a breakable thing is to break (`tiles.ron` `toughness`):
//! its integrity, the threshold a hit must pass to count at all, what it
//! resists, and what it leaves when it breaks. The rule that uses these is
//! [`crate::game::structure_damage`] (`docs/design/projectiles.md`,
//! decision 11).

use serde::{Deserialize, Serialize};

use super::Defs;
use crate::game::medical::DamageKind;

/// One breakable kind's toughness.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Toughness {
    /// Damage it takes to break, above 0.
    pub integrity: u32,
    /// A hit whose damage (after demolition and resistance) is at or below
    /// this does nothing, however often it lands.
    pub threshold: u32,
    /// Percent of each damage kind it keeps out, 0 to 100. Default: none.
    #[serde(default)]
    pub resist: Vec<(DamageKind, u32)>,
    /// Items left on its tile when it breaks: `(item id, count)`.
    /// Default: none.
    #[serde(default)]
    pub debris: Vec<(u16, u16)>,
    /// For a kind that leaves a wreck, what taking the wreck away gives
    /// back: `(item id, count)`. Default: none.
    #[serde(default)]
    pub salvage: Vec<(u16, u16)>,
}

impl Toughness {
    /// Percent of `kind` it keeps out.
    pub fn resist_pct(&self, kind: DamageKind) -> u32 {
        self.resist
            .iter()
            .find(|(k, _)| *k == kind)
            .map_or(0, |&(_, pct)| pct)
    }
}

impl Defs {
    /// Check every tile's toughness ([`Self::check_toughness`]).
    pub(super) fn validate_toughness(&self) -> Result<(), String> {
        for def in &self.tiles {
            if let Some(t) = &def.toughness {
                self.check_toughness(t, &format!("tiles.ron: {:?}", def.kind))?;
            }
        }
        Ok(())
    }

    /// Check the toughness of `what`: integrity above 0, resistances at
    /// most 100 percent and named once each, debris and salvage of known
    /// items.
    pub(super) fn check_toughness(&self, t: &Toughness, what: &str) -> Result<(), String> {
        if t.integrity == 0 {
            return Err(format!("{what} toughness: integrity must be above 0"));
        }
        for (i, &(kind, pct)) in t.resist.iter().enumerate() {
            if pct > 100 || t.resist[..i].iter().any(|(k, _)| *k == kind) {
                return Err(format!(
                    "{what} toughness: resist {kind:?} must be 0 to 100 and named once"
                ));
            }
        }
        let mut left = t.debris.iter().chain(&t.salvage);
        if let Some(&(item, _)) = left.find(|(id, _)| self.item(*id).is_none()) {
            return Err(format!(
                "{what} toughness: debris or salvage names unknown item {item}"
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::TileKind;

    /// The built-in defs with the wall's toughness changed by `change`.
    fn check(change: impl FnOnce(&mut Toughness)) -> Result<(), String> {
        let mut defs = Defs::builtin().clone();
        let wall = defs
            .tiles
            .iter_mut()
            .find(|d| d.kind == TileKind::Wall)
            .unwrap();
        change(wall.toughness.as_mut().unwrap());
        defs.validate_toughness()
    }

    #[test]
    fn bad_toughness_is_refused() {
        assert!(check(|_| ()).is_ok());
        assert!(check(|t| t.integrity = 0).is_err());
        assert!(check(|t| t.resist = vec![(DamageKind::Burn, 101)]).is_err());
        assert!(check(|t| t.resist = vec![(DamageKind::Burn, 1); 2]).is_err());
        assert!(check(|t| t.debris = vec![(9999, 1)]).is_err());
        assert!(check(|t| t.salvage = vec![(9999, 1)]).is_err());
    }
}
