//! A deal with the trader docked: what each side has and what it goes for
//! ([`TradeView`]), and making one ([`deal`]), all of it or nothing.

use std::collections::BTreeMap;

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use super::{trader, Stage, Trade};
use crate::game::activity::other as news;
use crate::game::defs::{Defs, TradeDef};
use crate::game::engine::GameEngine;
use crate::game::equipment::stock::pile_up;
use crate::game::grid::Grids;
use crate::game::items::use_up;
use crate::game::raid::entry::inner;
use crate::game::rng::SimRng;
use crate::game::schedule::with_grids;
use crate::game::view::{for_sale, ResourceGroup};
use crate::game::world::Item;

/// Some of a kind of item a trader has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Good {
    pub item: u16,
    pub count: u16,
}

/// What a trader brings: goods, by kind, and credits.
pub(super) fn stock(def: &TradeDef, rng: &mut SimRng) -> (Vec<Good>, u32) {
    let mut goods: BTreeMap<u16, u16> = BTreeMap::new();
    for _ in 0..rng.range(def.stacks.0.into(), def.stacks.1.into()) {
        let (item, count) = crate::game::sector::pick_loot(&def.goods, rng);
        let has = goods.entry(item).or_default();
        *has = has.saturating_add(count);
    }
    let goods = goods.into_iter().map(|(item, count)| Good { item, count });
    (goods.collect(), rng.range(def.purse.0, def.purse.1))
}

/// A kind of item either side has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradeRow {
    pub item: u16,
    pub name: String,
    pub group: ResourceGroup,
    /// How many the player could sell, and the trader has.
    pub ours: u32,
    pub theirs: u32,
    /// Credits the trader pays for one, and asks for one.
    pub pays: u32,
    pub asks: u32,
}

/// The trader docked and what there is to trade.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradeView {
    pub name: String,
    /// The player's credits, and the trader's.
    pub ours: u32,
    pub theirs: u32,
    /// Ticks until it leaves.
    pub left: u16,
    /// By group, then item kind.
    pub rows: Vec<TradeRow>,
}

impl TradeView {
    /// What the trader owes for `amounts` (bought above 0, sold below, by
    /// item kind): below 0, the player does.
    pub fn balance(&self, amounts: &BTreeMap<u16, i32>) -> i64 {
        let of = |row: &TradeRow| {
            let n = i64::from(amounts.get(&row.item).copied().unwrap_or(0));
            match n > 0 {
                true => -n * i64::from(row.asks),
                false => -n * i64::from(row.pays),
            }
        };
        self.rows.iter().map(of).sum()
    }

    /// Why `amounts` is no deal, if it isn't.
    pub fn refusal(&self, amounts: &BTreeMap<u16, i32>) -> Option<&'static str> {
        if amounts.values().all(|&n| n == 0) {
            return Some("Choose what to buy or sell");
        }
        for (item, &n) in amounts.iter().filter(|(_, &n)| n != 0) {
            let row = self.rows.iter().find(|r| r.item == *item);
            let has = row.map_or(0, |r| if n > 0 { r.theirs } else { r.ours });
            if n.unsigned_abs() > has {
                return Some("There are not that many");
            }
        }
        let balance = self.balance(amounts);
        if balance < -i64::from(self.ours) {
            return Some("You can't pay for that");
        }
        if balance > i64::from(self.theirs) {
            return Some("They can't pay for that");
        }
        None
    }
}

/// How many of each kind the player could sell.
fn sellable(world: &World, stacks: &[Entity]) -> BTreeMap<u16, u32> {
    let mut counts = BTreeMap::new();
    for item in stacks.iter().filter_map(|&e| world.get::<Item>(e)) {
        *counts.entry(item.item_type_id).or_default() += u32::from(item.stack_count);
    }
    counts
}

/// What there is to trade, with a trader docked.
fn view(world: &World, grids: &Grids) -> Option<TradeView> {
    let trader = trader(world)?;
    let Stage::Docked { left } = trader.stage else {
        return None;
    };
    let defs = world.resource::<Defs>();
    let ours = sellable(world, &for_sale(world, grids));
    let theirs = |id| trader.goods.iter().find(|g| g.item == id);
    let worth = defs.items.iter().filter(|d| d.value > 0);
    let mut rows: Vec<TradeRow> = worth
        .map(|d| TradeRow {
            item: d.id,
            name: d.name.clone(),
            group: ResourceGroup::of(defs, d.id),
            ours: ours.get(&d.id).copied().unwrap_or(0),
            theirs: theirs(d.id).map_or(0, |g| g.count.into()),
            pays: defs.trade.pays(d.value),
            asks: defs.trade.asks(d.value),
        })
        .filter(|r| r.ours + r.theirs > 0)
        .collect();
    let group = |g| ResourceGroup::ALL.iter().position(|&a| a == g);
    rows.sort_by_key(|r| (group(r.group), r.item));
    Some(TradeView {
        name: trader.name.clone(),
        ours: world.resource::<Trade>().credits,
        theirs: trader.credits,
        left,
        rows,
    })
}

/// Make the deal `amounts` with the trader docked: what is above 0 is
/// bought, what is below is sold, and credits make up the difference.
/// Nothing happens when any of it can't be done.
pub fn deal(
    world: &mut World,
    grids: &mut Grids,
    amounts: &BTreeMap<u16, i32>,
) -> Result<(), &'static str> {
    let view = view(world, grids).ok_or("No trader is docked")?;
    if let Some(why) = view.refusal(amounts) {
        return Err(why);
    }
    let sold = |item: u16| (-amounts.get(&item).copied().unwrap_or(0)).max(0) as u32;
    let mut to_go: BTreeMap<u16, u32> = view.rows.iter().map(|r| (r.item, sold(r.item))).collect();
    for stack in for_sale(world, grids) {
        let Some(&item) = world.get::<Item>(stack) else {
            continue;
        };
        if let Some(left) = to_go.get_mut(&item.item_type_id) {
            let n = u32::from(item.stack_count).min(*left);
            *left -= n;
            if n > 0 {
                use_up(world, stack, n as u16);
            }
        }
    }
    let balance = view.balance(amounts);
    let mut trade = world.resource_mut::<Trade>();
    trade.credits = (i64::from(trade.credits) + balance).max(0) as u32;
    let trader = trade.here.as_mut().ok_or("No trader is docked")?;
    trader.credits = (i64::from(trader.credits) - balance).max(0) as u32;
    let inside = inner(&trader.link.parent);
    for (&item, &n) in amounts {
        change(&mut trader.goods, item, n);
    }
    for (&item, &n) in amounts.iter().filter(|(_, &n)| n > 0) {
        pile_up(world, inside, item, n as u16);
    }
    news::deal(world, &view.name, balance);
    Ok(())
}

/// Take `n` of `item` out of `goods`, or with `n` below 0 add as many.
fn change(goods: &mut Vec<Good>, item: u16, n: i32) {
    let at = goods.partition_point(|g| g.item < item);
    if goods.get(at).is_none_or(|g| g.item != item) {
        goods.insert(at, Good { item, count: 0 });
    }
    let left = i32::from(goods[at].count) - n;
    goods[at].count = left.clamp(0, u16::MAX.into()) as u16;
    goods.retain(|g| g.count > 0);
}

impl GameEngine {
    /// The trader docked, and what there is to trade; `None` without one.
    pub fn trade_view(&self) -> Option<TradeView> {
        view(&self.ecs, self.grids())
    }

    /// Whether a trader is docked.
    pub fn trader_docked(&self) -> bool {
        trader(&self.ecs).is_some_and(|t| matches!(t.stage, Stage::Docked { .. }))
    }

    /// Make a deal with the trader docked ([`deal`]).
    pub fn trade(&mut self, amounts: &BTreeMap<u16, i32>) -> Result<(), &'static str> {
        with_grids(&mut self.ecs, |world, grids| deal(world, grids, amounts))
    }
}
