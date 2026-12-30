//! What the item window says of each item kind (`item_text.ron`): what
//! sort of thing it is, and what it is for. The simulation does not read
//! it; it is here so that every kind is checked to have its words.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::Defs;

/// One item kind's words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemText {
    /// The kind (`items.ron` id).
    pub item: u16,
    /// What sort of thing it is, in a word or three.
    pub class: String,
    /// What it is and what it is for, in a sentence or two.
    pub about: String,
    /// A remark under that, small and slanted: how it is measured or the
    /// like. Empty: none.
    #[serde(default)]
    pub note: String,
}

pub(super) fn builtin() -> Vec<ItemText> {
    Defs::builtin().item_text.clone()
}

impl Defs {
    /// The words of item kind `item`.
    pub fn item_text(&self, item: u16) -> Option<&ItemText> {
        self.item_text.iter().find(|t| t.item == item)
    }

    /// Every item kind has its words, once, and nothing else has.
    pub(super) fn validate_item_text(&self) -> Result<(), String> {
        let mut told = BTreeSet::new();
        for text in &self.item_text {
            let item = text.item;
            if self.item(item).is_none() || !told.insert(item) {
                return Err(format!(
                    "item_text.ron: item {item} is unknown or told twice"
                ));
            }
            if text.class.is_empty() || text.about.is_empty() {
                return Err(format!("item_text.ron: item {item} says nothing"));
            }
        }
        match self.items.iter().find(|d| !told.contains(&d.id)) {
            Some(d) => Err(format!("item_text.ron: {} ({}) is missing", d.name, d.id)),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sheet or a wafer is one unit of its material: all take up as much,
    /// stack alike and say so the same way.
    #[test]
    fn sheets_and_wafers_are_one_unit_each_and_say_so() {
        let defs = Defs::builtin();
        let made = defs.refining.recipes.iter().map(|r| r.output.0);
        let made: BTreeSet<u16> = made.collect();
        assert_eq!(made.len(), 10);
        let steel = defs.item(4).unwrap();
        for kind in made {
            let (def, text) = (defs.item(kind).unwrap(), defs.item_text(kind).unwrap());
            let name = &def.name;
            let form = name.split(' ').next_back().unwrap();
            assert!(["Sheet", "Wafer"].contains(&form), "{name}");
            assert_eq!(
                (def.volume_ml, def.max_stack),
                (steel.volume_ml, steel.max_stack),
                "{name}"
            );
            assert_eq!(text.class, "Refined material", "{name}");
            let starts = format!("One {} is the standard unit", form.to_lowercase());
            assert!(text.note.starts_with(&starts), "{name}");
        }
    }

    #[test]
    fn every_kind_is_told_of_once() {
        let mut defs = Defs::builtin().clone();
        defs.validate_item_text().unwrap();
        let text = defs.item_text.pop().unwrap();
        assert!(defs.validate_item_text().is_err());
        defs.item_text.extend([text.clone(), text]);
        assert!(defs.validate_item_text().is_err());
    }
}
