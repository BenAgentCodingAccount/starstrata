//! Outfit definitions (`outfits.ron`): what the player, crew and raiders start
//! wearing and carrying, keyed like `characters.ron` (who, role).

use serde::{Deserialize, Serialize};

use super::{Defs, Who};
use crate::game::equipment::EquipSlot;
use crate::game::routine::CrewRole;

/// One item an outfit puts in a slot, with what starts inside it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutfitItem {
    /// The slot it goes in.
    pub slot: EquipSlot,
    /// The item kind (`items.ron` id).
    pub item: u16,
    /// `(item id, count)` inside it, in order. Default: nothing.
    #[serde(default)]
    pub contents: Vec<(u16, u16)>,
}

/// One outfit: the player's, plain crew's, one crew role's, or a raider's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutfitDef {
    /// Player, crew or a raider.
    pub who: Who,
    /// The crew role it is for; `None` for the player and for crew
    /// without a role (or of a role with no entry of its own).
    #[serde(default)]
    pub role: Option<CrewRole>,
    /// What it puts on, one entry per slot.
    pub worn: Vec<OutfitItem>,
}

impl Defs {
    /// The outfit for `who` with `role`, falling back to the role-less
    /// entry when that role has none.
    pub fn outfit(&self, who: Who, role: Option<CrewRole>) -> Option<&OutfitDef> {
        let exact = |r: Option<CrewRole>| {
            self.outfits
                .iter()
                .find(move |d| d.who == who && d.role == r)
        };
        exact(role).or_else(|| exact(None))
    }

    /// Check `outfits.ron`: one entry per character, and each outfit could
    /// be put on as written (known items, each in a slot it fits, each
    /// slot used once and with its required slot worn, and contents that
    /// fit their container).
    pub(super) fn validate_outfits(&self) -> Result<(), String> {
        for (i, def) in self.outfits.iter().enumerate() {
            let twice = self.outfits[..i]
                .iter()
                .any(|d| d.who == def.who && d.role == def.role);
            if twice {
                return Err(format!(
                    "outfits.ron: {:?} {:?} has more than one entry",
                    def.who, def.role
                ));
            }
            self.validate_outfit(def)
                .map_err(|e| format!("outfits.ron: {:?} {:?}: {e}", def.who, def.role))?;
        }
        Ok(())
    }

    /// Check one outfit.
    fn validate_outfit(&self, def: &OutfitDef) -> Result<(), String> {
        let worn = |slot: EquipSlot| def.worn.iter().find(|w| w.slot == slot);
        let suit = worn(EquipSlot::OuterSuit).and_then(|w| self.item(w.item));
        for (i, w) in def.worn.iter().enumerate() {
            if def.worn[..i].iter().any(|o| o.slot == w.slot) {
                return Err(format!("{:?} is used twice", w.slot));
            }
            let item = self
                .item(w.item)
                .ok_or_else(|| format!("item id {} is not in items.ron", w.item))?;
            if !self.fits_slot(item, w.slot, suit) {
                return Err(format!("{} does not fit {:?}", item.name, w.slot));
            }
            if let Some(need) = self.slot(w.slot).requires {
                if worn(need).is_none() {
                    return Err(format!("{:?} needs {need:?} worn", w.slot));
                }
            }
            self.validate_contents(item, &w.contents)?;
        }
        Ok(())
    }

    /// Check that `contents` fit in `container` by size and tags.
    fn validate_contents(
        &self,
        container: &super::ItemDef,
        contents: &[(u16, u16)],
    ) -> Result<(), String> {
        if contents.is_empty() {
            return Ok(());
        }
        let storage = container
            .storage
            .as_ref()
            .ok_or_else(|| format!("{} holds nothing", container.name))?;
        let mut total: u64 = 0;
        for &(id, count) in contents {
            let item = self
                .item(id)
                .ok_or_else(|| format!("item id {id} is not in items.ron"))?;
            if !storage.admits(item) {
                return Err(format!("{} does not go in {}", item.name, container.name));
            }
            total += u64::from(item.volume_ml) * u64::from(count);
        }
        if total > u64::from(storage.capacity_ml) {
            return Err(format!(
                "{} holds {} ml, over its {} ml",
                container.name, total, storage.capacity_ml
            ));
        }
        Ok(())
    }
}
