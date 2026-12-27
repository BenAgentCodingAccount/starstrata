//! Telling a fabricator what to make, between ticks: from its window, with
//! someone possessed or in the free camera.

use super::{kind_in, Fabricating, Kept, Maker, Order, Owned, Pick, Run};
use crate::game::crafting::Ware;
use crate::game::defs::RecipeSlot;
use crate::game::world::{Position, TileKind};
use crate::game::GameEngine;

/// The most runs of one recipe in a queue.
pub const MOST_RUNS: u16 = 99;
/// The most of one thing to keep in stock.
pub const MOST_KEPT: u16 = 200;

impl Fabricating {
    /// `order` at the end of the queue, or added to one just like it.
    fn queue_more(&mut self, mut order: Order) {
        order.runs = order.runs.min(MOST_RUNS);
        match self.queue.iter_mut().find(|o| o.is_like(&order)) {
            Some(same) => same.runs = (same.runs + order.runs).min(MOST_RUNS),
            None => self.queue.push(order),
        }
    }

    /// `run` is done: one less queued.
    pub(super) fn ran(&mut self, run: &Run) {
        if let Some(order) = self.queue.iter_mut().find(|o| o.is_for(run)) {
            order.runs -= 1;
        }
        self.queue.retain(|o| o.runs > 0);
    }
}

impl GameEngine {
    /// Whether there is a fabricator or stove of the player's at `at`.
    pub fn is_players_fabricator(&self, at: Position) -> bool {
        self.players_maker(at).is_some()
    }

    /// Which of the two the player's at `at` is, if either.
    pub fn players_maker(&self, at: Position) -> Option<TileKind> {
        let grid = self.grids().get(at.grid).filter(|g| g.owner.is_player());
        let level = grid.and_then(|g| g.level(at.z));
        let kind = level.and_then(|l| l.tile_map.tile(at.x, at.y));
        kind.filter(|k| k.is_fabricator())
    }

    /// Queue `order` at the fabricator at `at`; nothing for one that can't be.
    pub fn order_fabrication(&mut self, at: Position, order: Order) {
        if order.is_valid(self.defs()) {
            self.tell_fabricator(at, order.recipe, |its| its.queue_more(order));
        }
    }

    /// Queue `runs` more of `recipe` at the fabricator at `at`, of what there
    /// is the most of.
    pub fn queue_fabrication(&mut self, at: Position, recipe: u16, runs: u16) {
        if let Some(picks) = self.usual_picks(recipe) {
            let maker = self.usual_maker(recipe);
            let order = Order {
                recipe,
                runs,
                picks,
                maker,
                plan: None,
            };
            self.order_fabrication(at, order);
        }
    }

    /// What to put into the slots of `recipe` unless told otherwise: what
    /// there is the most of that goes in, or the first that would.
    pub fn usual_picks(&self, recipe: u16) -> Option<Vec<Pick>> {
        let defs = self.defs();
        let owned = Owned::now(&self.ecs, self.grids());
        let usual = |slot: &RecipeSlot| {
            if let Some(item) = slot.exact().filter(|_| !defs.slot_asks_which(slot)) {
                return Pick::Any(item);
            }
            let kinds = defs.slot_kinds(slot);
            let all = kinds.iter().flat_map(|&kind| owned.wares_of(kind));
            let most = all.max_by_key(|&(w, n)| (n, std::cmp::Reverse(w)));
            let first = kinds.first().copied().unwrap_or(0);
            Pick::This(most.map_or(first.into(), |(w, _)| w))
        };
        let recipe = defs.fabricator.recipe(recipe)?;
        Some(recipe.slots.iter().map(usual).collect())
    }

    /// Who makes `recipe` unless told otherwise: the best there is where it
    /// shows, else anyone.
    pub fn usual_maker(&self, recipe: u16) -> Maker {
        let defs = self.defs();
        let made = defs.fabricator.recipe(recipe).map(|r| r.output.0);
        match made.is_some_and(|item| !defs.crafting.stats_of(item).is_empty()) {
            true => Maker::Best,
            false => Maker::Anyone,
        }
    }

    /// Make `runs` the runs of line `line` of the queue at `at`; 0 takes it
    /// out. What was put in for it comes back out on the next tick.
    pub fn set_fabrication_runs(&mut self, at: Position, line: usize, runs: u16) {
        self.tell_queue(at, |queue| {
            if let Some(order) = queue.get_mut(line) {
                order.runs = runs.min(MOST_RUNS);
            }
            queue.retain(|o| o.runs > 0);
        });
    }

    /// Move line `line` of the queue at `at` one up, or down.
    pub fn move_fabrication(&mut self, at: Position, line: usize, up: bool) {
        self.tell_queue(at, |queue| {
            let other = if up { line.wrapping_sub(1) } else { line + 1 };
            if line < queue.len() && other < queue.len() {
                queue.swap(line, other);
            }
        });
    }

    /// Have the fabricator at `at` keep things in stock as `kept` says; with
    /// a count of 0, no more of its recipe. Nothing for what can't be.
    pub fn keep_in_stock(&mut self, at: Position, mut kept: Kept) {
        if !kept.is_valid(self.defs()) {
            return;
        }
        kept.count = kept.count.min(MOST_KEPT);
        self.tell_fabricator(at, kept.recipe, |its| {
            match its.keep.binary_search_by_key(&kept.recipe, |k| k.recipe) {
                Ok(i) if kept.count == 0 => drop(its.keep.remove(i)),
                Ok(i) => its.keep[i] = kept,
                Err(_) if kept.count == 0 => {}
                Err(i) => its.keep.insert(i, kept),
            }
        });
    }

    /// How to keep what `recipe` makes, of the materials of `picks` alone.
    pub fn kept_of(&self, recipe: u16, picks: &[Pick], maker: Maker) -> Option<Kept> {
        let (defs, variants) = (self.defs(), self.ecs.resource());
        let list = |pick: &Pick| match *pick {
            Pick::Any(_) => Vec::new(),
            Pick::This(ware) => vec![kind_in(defs, variants, ware)],
        };
        let kept = Kept {
            recipe,
            count: 0,
            lists: picks.iter().map(list).collect(),
            maker,
        };
        kept.is_valid(defs).then_some(kept)
    }

    /// How many of just `ware` the player owns.
    pub fn owned_of(&self, ware: Ware) -> u32 {
        Owned::now(&self.ecs, self.grids()).of_ware(ware)
    }

    /// The material `ware` is named for: "Steel", or "Plain" for none.
    pub fn ware_made_of(&self, ware: Ware) -> String {
        let crafting = &self.defs().crafting;
        let of = ware.material(self.defs(), self.ecs.resource());
        let of = of.and_then(|m| crafting.material(m));
        of.map_or("Plain".to_string(), |m| m.name.clone())
    }

    /// What `ware` is called.
    pub fn ware_name(&self, ware: Ware) -> String {
        ware.name(&self.ecs)
    }

    /// `wares` as `"2 Titanium 6 + 1 Machine Parts"`.
    pub fn wares_string(&self, wares: &[(Ware, u16)]) -> String {
        let each = wares.iter();
        let each = each.map(|&(ware, n)| format!("{n} {}", self.ware_name(ware)));
        each.collect::<Vec<_>>().join(" + ")
    }

    /// Have the fabricator at `at` keep `count` of what `recipe` makes in
    /// stock, made of what there is the most of; 0 to stop.
    pub fn keep_fabricated(&mut self, at: Position, recipe: u16, count: u16) {
        let maker = self.usual_maker(recipe);
        let picks = self.usual_picks(recipe).unwrap_or_default();
        if let Some(kept) = self.kept_of(recipe, &picks, maker) {
            self.keep_in_stock(at, Kept { count, ..kept });
        }
    }

    /// Change the queue of the player's fabricator at `at`.
    fn tell_queue(&mut self, at: Position, tell: impl FnOnce(&mut Vec<Order>)) {
        if self.players_maker(at).is_none() {
            return;
        }
        let grid = self.grids_mut().get_mut(at.grid);
        if let Some(level) = grid.and_then(|g| g.level_mut(at.z)) {
            if let Some(its) = level.fabricators.get_mut(&at.xy()) {
                tell(&mut its.queue);
            }
            level.fabricators.retain(|_, its| !its.is_idle());
        }
    }

    /// Change what the player's fabricator at `at` is to make; nothing for
    /// a `recipe` it can't make.
    fn tell_fabricator(&mut self, at: Position, recipe: u16, tell: impl FnOnce(&mut Fabricating)) {
        let maker = self.defs().fabricator.recipe(recipe).map(|r| r.tab.maker());
        if maker.is_none() || self.players_maker(at) != maker {
            return;
        }
        let grid = self.grids_mut().get_mut(at.grid);
        if let Some(level) = grid.and_then(|g| g.level_mut(at.z)) {
            tell(level.fabricators.entry(at.xy()).or_default());
            level.fabricators.retain(|_, its| !its.is_idle());
        }
    }
}
