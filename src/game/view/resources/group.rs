//! The broad groups the resource readout sorts kinds of item into
//! ([`ResourceGroup`]): what each stockpile filter takes, and what no
//! filter does split into tools, clothing and the rest.

use serde::{Deserialize, Serialize};

use crate::game::defs::{Defs, StockpileFilter};

/// A broad group of kinds of item, in the order the readout lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ResourceGroup {
    Materials,
    Fuel,
    Food,
    Medical,
    Weapons,
    Tools,
    Clothing,
    /// The rest. Options files from before tools and clothing had groups of
    /// their own call it `All`.
    #[serde(alias = "All")]
    Other,
}

impl ResourceGroup {
    pub const ALL: [ResourceGroup; 8] = [
        Self::Materials,
        Self::Fuel,
        Self::Food,
        Self::Medical,
        Self::Weapons,
        Self::Tools,
        Self::Clothing,
        Self::Other,
    ];

    /// What it is called.
    pub fn name(self) -> &'static str {
        match self {
            Self::Materials => "Materials",
            Self::Fuel => "Fuel and batteries",
            Self::Food => "Food",
            Self::Medical => "Medical items",
            Self::Weapons => "Weapons and ammo",
            Self::Tools => "Tools",
            Self::Clothing => "Clothing and gear",
            Self::Other => "Other items",
        }
    }

    /// The one group item kind `item` is in.
    pub fn of(defs: &Defs, item: u16) -> Self {
        match defs.resource_category(item) {
            StockpileFilter::Materials => Self::Materials,
            StockpileFilter::Fuel => Self::Fuel,
            StockpileFilter::Medical => Self::Medical,
            StockpileFilter::Weapons => Self::Weapons,
            StockpileFilter::Food => Self::Food,
            StockpileFilter::All => match defs.item(item) {
                Some(d) if d.has_tag("tool") => Self::Tools,
                Some(d) if !d.slots.is_empty() || d.has_tag("clothing") => Self::Clothing,
                _ => Self::Other,
            },
        }
    }
}
