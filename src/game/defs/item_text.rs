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
