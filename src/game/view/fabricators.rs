//! A fabricator for its window: what it can make, what there is to make it
//! from, and what it was told.

use super::owned_counts;
use crate::game::defs::FabTab;
use crate::game::defs::{Defs, Skill};
use crate::game::engine::GameEngine;
use crate::game::fabricator::{status, Status};
use crate::game::workplace::level_of;
use crate::game::world::Position;

/// Some of a kind of item, and how many there are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FabItem {
    pub item: u16,
    pub name: String,
    pub count: u16,
    /// How many the player has, wherever it is.
    pub have: u32,
}

/// One recipe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FabRecipe {
    pub id: u16,
    pub name: String,
    pub tab: FabTab,
    pub inputs: Vec<FabItem>,
    pub output: FabItem,
    pub skill: (Skill, u8),
    /// Runs queued.
    pub queued: u16,
    /// How many to keep in stock; 0 for not kept.
    pub keep: u16,
}

impl FabRecipe {
    /// Whether there are the materials for a run.
    pub fn affordable(&self) -> bool {
        self.inputs.iter().all(|i| i.have >= u32::from(i.count))
    }
}

/// A fabricator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FabricatorView {
    pub at: Position,
    pub status: Status,
    /// [`Self::status`] in words.
    pub says: String,
    pub recipes: Vec<FabRecipe>,
}

impl GameEngine {
    /// The player's fabricator at `at`, if there is one.
    pub fn fabricator_view(&self, at: Position) -> Option<FabricatorView> {
        if !self.is_players_fabricator(at) {
            return None;
        }
        let defs: &Defs = self.defs();
        let status = status(self.grids(), defs, at)?;
        let its = level_of(self.grids(), at)?.fabricators.get(&at.xy());
        let its = its.cloned().unwrap_or_default();
        let owned = owned_counts(&self.ecs, self.grids());
        let item = |&(item, count): &(u16, u16)| FabItem {
            item,
            name: defs.item_name(item).to_string(),
            count,
            have: owned.get(&item).copied().unwrap_or(0),
        };
        let recipes = defs.fabricator.recipes.iter().map(|r| {
            let queued = its.queue.iter().find(|q| q.0 == r.id);
            FabRecipe {
                id: r.id,
                name: r.name.clone(),
                tab: r.tab,
                inputs: r.inputs.iter().map(item).collect(),
                output: item(&r.output),
                skill: r.min_skill,
                queued: queued.map_or(0, |q| q.1),
                keep: its.keep.get(&r.id).copied().unwrap_or(0),
            }
        });
        Some(FabricatorView {
            at,
            status,
            says: status.label(defs),
            recipes: recipes.collect(),
        })
    }

    /// The player's fabricator the possessed person faces, when E there
    /// has nothing to put in or to work at: its window opens instead.
    pub fn faced_idle_fabricator(&self) -> Option<Position> {
        use crate::game::fabricator::{is_ready, takes};
        use crate::game::world::TileKind;
        let who = self.player()?;
        let at = crate::game::workplace::faced(&self.ecs, self.grids(), who, TileKind::Fabricator)
            .filter(|&at| self.is_players_fabricator(at))?;
        let hand = crate::game::equipment::carried::active_stack(&self.ecs, who);
        let puts_in = hand.is_some_and(|i| takes(&self.ecs, self.grids(), at, i) > 0);
        let site = crate::game::workplace::has_site(&self.ecs, at);
        let busy = puts_in || is_ready(self.grids(), self.defs(), at) || site;
        (!busy).then_some(at)
    }
}
