//! A fabricator or stove for its window: what it can make, what there is to make it
//! from, and what it was told.

use crate::game::defs::{Boost, Defs, FabRecipeDef, FabTab, Skill};
use crate::game::engine::GameEngine;
use crate::game::fabricator::{status, Owned, Status};
use crate::game::workplace::level_of;
use crate::game::world::{Position, TileKind};

/// Some of a kind of item, and how many there are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FabItem {
    pub item: u16,
    pub name: String,
    pub count: u16,
    /// How many the player has, wherever it is.
    pub have: u32,
    /// Whether it is a component, which can be asked for of one material: of
    /// any, or of the one in its name.
    pub choice: bool,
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
    /// What eating it does for a while, and for how many seconds.
    pub boost: Option<(Boost, u32)>,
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
    /// Which it is, and its name.
    pub kind: TileKind,
    pub name: String,
    pub status: Status,
    /// [`Self::status`] in words.
    pub says: String,
    pub recipes: Vec<FabRecipe>,
}

impl GameEngine {
    /// The player's fabricator at `at`, if there is one.
    pub fn fabricator_view(&self, at: Position) -> Option<FabricatorView> {
        let kind = self.players_maker(at)?;
        let defs: &Defs = self.defs();
        let status = status(self.grids(), defs, at)?;
        let its = level_of(self.grids(), at)?.fabricators.get(&at.xy());
        let its = its.cloned().unwrap_or_default();
        let owned = Owned::now(&self.ecs, self.grids());
        let item = |&(item, count): &(u16, u16)| FabItem {
            item,
            name: defs.item_name(item).to_string(),
            count,
            have: owned.of(item),
            choice: false,
        };
        // A component names what it is to be made of, and counts only those.
        let input = |r: &FabRecipeDef, &(kind, count): &(u16, u16)| {
            if defs.crafting.product(kind).is_none() {
                return item(&(kind, count));
            }
            let of = its.chosen.get(&(r.id, kind)).copied();
            FabItem {
                have: owned.for_recipe(&its, r.id, kind),
                name: defs.made_name(kind, of),
                choice: true,
                ..item(&(kind, count))
            }
        };
        let own = defs.fabricator.recipes.iter();
        let own = own.filter(|r| r.tab.maker() == kind);
        let recipes = own.map(|r| {
            let queued = its.queue.iter().find(|q| q.0 == r.id);
            FabRecipe {
                id: r.id,
                name: r.name.clone(),
                tab: r.tab,
                inputs: r.inputs.iter().map(|i| input(r, i)).collect(),
                output: FabItem {
                    name: defs.made_name(r.output.0, r.material(defs)),
                    have: owned.made_by(defs, r),
                    ..item(&r.output)
                },
                skill: r.min_skill,
                boost: defs.item(r.output.0).and_then(|i| i.food.as_ref()?.boost),
                queued: queued.map_or(0, |q| q.1),
                keep: its.keep.get(&r.id).copied().unwrap_or(0),
            }
        });
        Some(FabricatorView {
            at,
            kind,
            name: defs.tile(kind).name.clone(),
            status,
            says: status.label(defs),
            recipes: recipes.collect(),
        })
    }

    /// The player's fabricator the possessed person faces, when E there
    /// has nothing to put in or to work at: its window opens instead.
    pub fn faced_idle_fabricator(&self) -> Option<Position> {
        use crate::game::fabricator::{faced_maker, is_ready, takes};
        let who = self.player()?;
        let at = faced_maker(&self.ecs, self.grids(), who)
            .filter(|&at| self.is_players_fabricator(at))?;
        let hand = crate::game::equipment::carried::active_stack(&self.ecs, who);
        let puts_in = hand.is_some_and(|i| takes(&self.ecs, self.grids(), at, i) > 0);
        let site = crate::game::workplace::has_site(&self.ecs, at);
        let busy = puts_in || is_ready(self.grids(), self.defs(), at) || site;
        (!busy).then_some(at)
    }
}
