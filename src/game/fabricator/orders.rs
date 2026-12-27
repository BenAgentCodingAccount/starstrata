//! Telling a fabricator what to make, between ticks: from its window, with
//! someone possessed or in the free camera.

use super::Fabricating;
use crate::game::defs::FabRecipeDef;
use crate::game::world::{Position, TileKind};
use crate::game::GameEngine;

/// The most runs of one recipe in a queue.
pub const MOST_RUNS: u16 = 99;
/// The most of one thing to keep in stock.
pub const MOST_KEPT: u16 = 200;

impl Fabricating {
    /// `more` runs of `recipe` at the end of the queue, or added to those
    /// there already.
    fn queue_more(&mut self, recipe: u16, more: u16) {
        match self.queue.iter_mut().find(|(id, _)| *id == recipe) {
            Some((_, runs)) => *runs = runs.saturating_add(more).min(MOST_RUNS),
            None => self.queue.push((recipe, more.min(MOST_RUNS))),
        }
    }

    /// A run of `recipe` is done: one less queued.
    pub(super) fn ran(&mut self, recipe: u16) {
        if let Some((_, runs)) = self.queue.iter_mut().find(|(id, _)| *id == recipe) {
            *runs -= 1;
        }
        self.queue.retain(|&(_, runs)| runs > 0);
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

    /// Queue `runs` more of `recipe` at the fabricator at `at`.
    pub fn queue_fabrication(&mut self, at: Position, recipe: u16, runs: u16) {
        if runs > 0 {
            self.tell_fabricator(at, recipe, |its| its.queue_more(recipe, runs));
        }
    }

    /// Take every run of `recipe` out of the queue at `at`. What was put in
    /// for it comes back out on the next tick.
    pub fn clear_fabrication(&mut self, at: Position, recipe: u16) {
        self.tell_fabricator(at, recipe, |its| {
            its.queue.retain(|&(id, _)| id != recipe);
        });
    }

    /// Have the fabricator at `at` keep `count` of what `recipe` makes in
    /// stock; 0 to stop.
    pub fn keep_fabricated(&mut self, at: Position, recipe: u16, count: u16) {
        self.tell_fabricator(at, recipe, |its| {
            match count.min(MOST_KEPT) {
                0 => its.keep.remove(&recipe),
                n => its.keep.insert(recipe, n),
            };
        });
    }

    /// Have the fabricator at `at` make `recipe` with only those of the
    /// component `item` made of the next material there is, after the last of
    /// them of any again.
    pub fn choose_component(&mut self, at: Position, recipe: u16, item: u16) {
        let takes = |r: &FabRecipeDef| r.inputs.iter().any(|i| i.0 == item);
        if !self.defs().fabricator.recipe(recipe).is_some_and(takes) {
            return;
        }
        let of = self.defs().component_materials(item);
        self.tell_fabricator(at, recipe, |its| {
            let next = match its.chosen.get(&(recipe, item)) {
                None => 0,
                Some(now) => 1 + of.iter().position(|m| m == now).unwrap_or(of.len()),
            };
            match of.get(next) {
                Some(&material) => its.chosen.insert((recipe, item), material),
                None => its.chosen.remove(&(recipe, item)),
            };
        });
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
