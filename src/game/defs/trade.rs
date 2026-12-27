//! Traders (`trade.ron`): how often they come, what they bring and what they
//! pay ([`crate::game::trade`]).

use serde::{Deserialize, Serialize};

use super::{Defs, LootDef};
use crate::game::crafting::grade::FINEST;

/// `trade.ron`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeDef {
    pub start_credits: u32,
    /// Ticks until the first one, (least, most).
    pub first_ticks: (u32, u32),
    /// Ticks from one leaving to the next, (least, most).
    pub every_ticks: (u32, u32),
    pub stay_ticks: u16,
    pub from_tiles: u16,
    /// In 1/65536 tiles a tick.
    pub speed: i64,
    pub buys_percent: u32,
    pub sells_percent: u32,
    /// The credits one brings, (least, most).
    pub purse: (u32, u32),
    pub names: Vec<String>,
    /// How good the materials among them are, (least, most).
    pub grades: (u8, u8),
    /// How many picks from `goods` one has, (least, most).
    pub stacks: (u16, u16),
    pub goods: Vec<LootDef>,
}

impl TradeDef {
    /// What a trader pays for one thing worth `value`.
    pub fn pays(&self, value: u32) -> u32 {
        value * self.buys_percent / 100
    }

    /// What a trader asks for one, never nothing.
    pub fn asks(&self, value: u32) -> u32 {
        (value * self.sells_percent).div_ceil(100).max(1)
    }
}

impl Defs {
    /// `trade.ron` makes sense.
    pub(super) fn validate_trade(&self) -> Result<(), String> {
        let def = &self.trade;
        let spans = [def.first_ticks, def.every_ticks, def.purse];
        if spans.iter().any(|(least, most)| least > most) || def.stacks.0 > def.stacks.1 {
            return Err("trade.ron: spans are (least, most)".into());
        }
        if def.grades.0 == 0 || def.grades.0 > def.grades.1 || def.grades.1 > FINEST {
            return Err(format!("trade.ron: grades go from 1 to {FINEST}"));
        }
        if def.speed <= 0 || def.names.is_empty() || def.stay_ticks == 0 {
            return Err("trade.ron: speed and stay_ticks above 0, and a name".into());
        }
        // Else buying and selling the same thing would make credits.
        if def.sells_percent < def.buys_percent {
            return Err("trade.ron: sells_percent below buys_percent".into());
        }
        let fine = |l: &LootDef| {
            let worth = self.item(l.item).is_some_and(|d| d.value > 0);
            worth && l.weight > 0 && l.count.0 > 0 && l.count.0 <= l.count.1
        };
        match def.goods.iter().find(|l| !fine(l)) {
            Some(bad) => Err(format!("trade.ron: bad goods: {bad:?}")),
            None if def.goods.is_empty() => Err("trade.ron: no goods".into()),
            None => Ok(()),
        }
    }
}
