//! What each kind of stockpile takes (`stockpiles.ron`): the filters a
//! stockpile tile can have, and the item tags each one takes.

use serde::{Deserialize, Serialize};

use super::Defs;

/// What a stockpile tile takes ([`crate::game::storage::stockpile`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum StockpileFilter {
    All,
    Materials,
    Fuel,
    Medical,
    Weapons,
    Food,
}

impl StockpileFilter {
    pub const ALL: [StockpileFilter; 6] = [
        Self::All,
        Self::Materials,
        Self::Fuel,
        Self::Medical,
        Self::Weapons,
        Self::Food,
    ];
}

/// One kind of stockpile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StockpileDef {
    pub filter: StockpileFilter,
    /// The name shown in the build palette.
    pub name: String,
    /// An item goes there when it has one of these tags; empty: any item.
    pub tags: Vec<String>,
    /// The tint its tiles are drawn with, `(r, g, b)`.
    pub color: (u8, u8, u8),
}

impl Defs {
    /// The stockpile of kind `filter`.
    pub fn stockpile(&self, filter: StockpileFilter) -> &StockpileDef {
        self.stockpiles
            .iter()
            .find(|d| d.filter == filter)
            .expect("validated: one entry per stockpile filter")
    }

    /// Whether a stockpile of kind `filter` takes items of kind `item_type`
    /// (an unknown kind: only `All` does).
    pub fn stockpile_takes(&self, filter: StockpileFilter, item_type: u16) -> bool {
        let tags = &self.stockpile(filter).tags;
        tags.is_empty() || self.item(item_type).is_some_and(|d| d.has_any_tag(tags))
    }

    /// The group item kind `item_type` counts in among the player's
    /// resources: the first filter with tags that takes it, else `All`.
    pub fn resource_category(&self, item_type: u16) -> StockpileFilter {
        StockpileFilter::ALL
            .into_iter()
            .filter(|&f| !self.stockpile(f).tags.is_empty())
            .find(|&f| self.stockpile_takes(f, item_type))
            .unwrap_or(StockpileFilter::All)
    }

    /// The groups of [`Defs::resource_category`] and what each is called,
    /// what no filter takes ("Other") last.
    pub fn resource_categories(&self) -> impl Iterator<Item = (StockpileFilter, &str)> {
        let named = StockpileFilter::ALL
            .into_iter()
            .filter(|&f| f != StockpileFilter::All)
            .map(|f| (f, self.stockpile(f).name.as_str()));
        named.chain([(StockpileFilter::All, "Other")])
    }

    /// `stockpiles.ron` has exactly one entry per filter.
    pub(super) fn validate_stockpiles(&self) -> Result<(), String> {
        for filter in StockpileFilter::ALL {
            let n = self
                .stockpiles
                .iter()
                .filter(|d| d.filter == filter)
                .count();
            if n != 1 {
                return Err(format!(
                    "stockpiles.ron: {filter:?} has {n} entries, needs exactly 1"
                ));
            }
        }
        Ok(())
    }
}
