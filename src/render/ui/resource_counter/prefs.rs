//! What the player chose to see in the resource readout. Kept in the
//! options file (`starstrata.toml`), never in a save: it changes nothing in
//! the game.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::game::view::{Amount, ResourceGroup, ResourceRow};

/// The readout's settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ResourcePrefs {
    /// Only the header shows.
    pub collapsed: bool,
    /// Count everything owned, not only what is in stockpiles.
    pub count_owned: bool,
    /// Show it while someone is possessed, too.
    pub show_possessed: bool,
    /// Categories not shown.
    pub hidden_categories: BTreeSet<ResourceGroup>,
    /// Categories whose kinds each have a line of their own; any other is
    /// one line for all of it.
    pub listed_categories: BTreeSet<ResourceGroup>,
    /// Kinds of item never shown, by id.
    pub hidden_items: BTreeSet<u16>,
    /// Kinds always on a line of their own, even with none left, by id.
    pub pinned_items: BTreeSet<u16>,
}

/// What building runs on is listed kind by kind; the rest is a line a
/// category.
impl Default for ResourcePrefs {
    fn default() -> Self {
        Self {
            collapsed: false,
            count_owned: false,
            show_possessed: false,
            hidden_categories: BTreeSet::new(),
            listed_categories: [ResourceGroup::Materials, ResourceGroup::Fuel].into(),
            hidden_items: BTreeSet::new(),
            pinned_items: BTreeSet::new(),
        }
    }
}

/// When a kind of item shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemShown {
    /// While there is some, as its category does.
    Auto,
    /// Always, on its own line.
    Pinned,
    /// Never.
    Hidden,
}

fn toggle(set: &mut BTreeSet<ResourceGroup>, group: ResourceGroup) {
    if !set.remove(&group) {
        set.insert(group);
    }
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

    pub fn toggle_category(&mut self, group: ResourceGroup) {
        toggle(&mut self.hidden_categories, group);
    }

    /// Whether each kind of `group` has a line of its own.
    pub fn lists(&self, group: ResourceGroup) -> bool {
        self.listed_categories.contains(&group)
    }

    /// Give the kinds of `group` a line each, or one for all.
    pub fn toggle_listed(&mut self, group: ResourceGroup) {
        toggle(&mut self.listed_categories, group);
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
