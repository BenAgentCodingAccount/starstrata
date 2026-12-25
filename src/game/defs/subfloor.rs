//! Definitions of the things laid on the subfloor (`subfloor.ron`): what
//! each kind costs, which tiles it is laid on, what it joins when drawn
//! and its picture (`crate::game::world::subfloor`).

use serde::{Deserialize, Serialize};

use super::Defs;
use crate::game::world::{SubfloorKind, TileKind};

/// One kind of thing laid on the subfloor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubfloorDef {
    /// Which kind.
    pub kind: SubfloorKind,
    /// Shown in the build menu, on sites and in tooltips.
    pub name: String,
    /// The build palette's tab it is listed under.
    pub palette: super::PaletteTab,
    /// The colour that tells it from the others, in lists. Only viewports
    /// read it.
    pub color: (u8, u8, u8),
    /// `(item id, count)` taken when its site is placed, refunded when it
    /// is taken up.
    #[serde(default)]
    pub cost: Vec<(u16, u16)>,
    /// The tile kinds it can be laid on: bare subfloor, so the plate comes
    /// up first.
    pub lays_on: Vec<TileKind>,
    /// Tile kinds it runs into when drawn, besides more of itself (a cable
    /// into a machine). Only viewports read it. Default: none.
    #[serde(default)]
    pub joins: Vec<TileKind>,
    /// Its picture: a folder under `assets/sprites/` holding one image per
    /// set of sides it joins (`<name>_<nesw>.png`, `<name>_none.png`).
    /// Only viewports read it. Default: none.
    #[serde(default)]
    pub sprite: String,
}

impl Defs {
    /// The definition of subfloor kind `kind`.
    pub fn subfloor(&self, kind: SubfloorKind) -> &SubfloorDef {
        self.subfloor
            .iter()
            .find(|d| d.kind == kind)
            .expect("validated definitions cover every subfloor kind")
    }

    /// Check `subfloor.ron`: one entry per kind, each laid on something,
    /// costs naming known items.
    pub(super) fn validate_subfloor(&self) -> Result<(), String> {
        for kind in SubfloorKind::ALL {
            let n = self.subfloor.iter().filter(|d| d.kind == kind).count();
            if n != 1 {
                return Err(format!(
                    "subfloor.ron: {kind:?} has {n} entries, needs exactly 1"
                ));
            }
        }
        for def in &self.subfloor {
            if def.lays_on.is_empty() {
                return Err(format!("subfloor.ron: {} is laid on nothing", def.name));
            }
            if let Some((id, _)) = def.cost.iter().find(|(id, _)| self.item(*id).is_none()) {
                return Err(format!(
                    "subfloor.ron: {} costs item id {id}, which items.ron does not define",
                    def.name
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cable_is_laid_on_bare_subfloor_and_joins_what_it_powers() {
        let cable = Defs::builtin().subfloor(SubfloorKind::Cable);
        assert_eq!(cable.lays_on, vec![TileKind::Subfloor]);
        assert_eq!(cable.cost, vec![(5, 1)]);
        assert!(cable.joins.contains(&TileKind::Machine));
        assert_eq!(cable.sprite, "subfloor/cable");
    }

    #[test]
    fn a_kind_laid_on_nothing_is_refused() {
        let mut defs = Defs::builtin().clone();
        defs.subfloor[0].lays_on.clear();
        assert!(defs.validate().unwrap_err().contains("laid on nothing"));
    }
}
