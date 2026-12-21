//! What the player chose to see in the resource readout. Kept in the
//! options file (`starstrata.toml`), never in a save: it changes nothing in
//! the game.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::game::defs::StockpileFilter;
use crate::game::view::{Amount, ResourceRow};

/// The readout's settings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ResourcePrefs {
    /// Only the header shows.
    pub collapsed: bool,
    /// Count everything owned, not only what is in stockpiles.
    pub count_owned: bool,
    /// Show it while someone is possessed, too.
    pub show_possessed: bool,
    /// Categories not shown (`All` is "Other": what no other takes).
    pub hidden_categories: BTreeSet<StockpileFilter>,
    /// Kinds of item never shown, by id.
    pub hidden_items: BTreeSet<u16>,
    /// Kinds shown even with none left, by id.
    pub pinned_items: BTreeSet<u16>,
}

/// When a kind of item shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemShown {
    /// While there is some.
    Auto,
    /// Always.
    Pinned,
    /// Never.
    Hidden,
}

impl ResourcePrefs {
    pub fn item(&self, item: u16) -> ItemShown {
        if self.hidden_items.contains(&item) {
            ItemShown::Hidden
        } else if self.pinned_items.contains(&item) {
            ItemShown::Pinned
        } else {
            ItemShown::Auto
        }
    }

    /// The next of auto, pinned and hidden, round.
    pub fn cycle_item(&mut self, item: u16) {
        match self.item(item) {
            ItemShown::Auto => {
                self.pinned_items.insert(item);
            }
            ItemShown::Pinned => {
                self.pinned_items.remove(&item);
                self.hidden_items.insert(item);
            }
            ItemShown::Hidden => {
                self.hidden_items.remove(&item);
            }
        }
    }

    pub fn toggle_category(&mut self, filter: StockpileFilter) {
        if !self.hidden_categories.remove(&filter) {
            self.hidden_categories.insert(filter);
        }
    }

    /// The amount of `row` that is counted.
    pub fn amount(&self, row: &ResourceRow) -> Amount {
        if self.count_owned {
            row.owned
        } else {
            row.stockpiled
        }
    }

    /// Whether `row` shows, its category shown.
    pub fn shows(&self, row: &ResourceRow) -> bool {
        match self.item(row.item) {
            ItemShown::Auto => self.amount(row).total > 0,
            ItemShown::Pinned => true,
            ItemShown::Hidden => false,
        }
    }
}
