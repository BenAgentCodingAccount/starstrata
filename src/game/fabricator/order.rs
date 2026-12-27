//! What a fabricator is told: how many runs of a recipe, what goes into each
//! of its slots and who is to make it.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use super::owned::Owned;
use crate::game::allegiance::allegiance_of;
use crate::game::crafting::grade::grade_of;
use crate::game::crafting::{ItemVariants, Ware};
use crate::game::defs::{Defs, FabRecipeDef, RecipeSlot};
use crate::game::grid::Grids;
use crate::game::medical::is_downed;
use crate::game::people::people;
use crate::game::persist_index::by_id;
use crate::game::skills;
use crate::game::world::{PersistId, Position};

/// What goes into a slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pick {
    /// Whichever there is of an item kind: it makes no difference.
    Any(u16),
    /// Just this, and never anything in its place.
    This(Ware),
}

impl Pick {
    pub fn item(self) -> u16 {
        match self {
            Self::Any(item) => item,
            Self::This(ware) => ware.item,
        }
    }

    pub fn takes(self, ware: Ware) -> bool {
        match self {
            Self::Any(item) => item == ware.item,
            Self::This(only) => only == ware,
        }
    }

    /// The very thing to put in, with `count` of it to be had.
    fn found(self, variants: &ItemVariants, owned: &Owned, count: u16) -> Option<Ware> {
        let enough = |n: u32| n >= u32::from(count);
        match self {
            Self::This(ware) => Some(ware).filter(|&w| enough(owned.of_ware(w))),
            // The worst, where it makes no difference.
            Self::Any(item) => {
                let all = owned.free_of(item).filter(|&(_, n)| enough(n));
                let all = all.map(|(w, _)| w);
                all.min_by_key(|w| grade_of(variants, w.variant))
            }
        }
    }
}

/// Who is to make something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Maker {
    /// Nobody less skilled than the best there is.
    #[default]
    Best,
    /// Whoever is skilled enough for the recipe.
    Anyone,
    /// This person (by `PersistId`).
    This(u64),
}

/// One thing being made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    pub recipe: u16,
    /// What goes into each slot, in the recipe's order.
    pub fill: Vec<Ware>,
    pub maker: Maker,
    /// The plan (by `PersistId`) that waits for it.
    pub plan: Option<u64>,
}

/// So many runs of a recipe, all alike.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Order {
    pub recipe: u16,
    pub runs: u16,
    /// What goes into each slot, in the recipe's order.
    pub picks: Vec<Pick>,
    pub maker: Maker,
    /// The plan (by `PersistId`) that waits for what it makes: with that
    /// gone, so is this.
    pub plan: Option<u64>,
}

impl Order {
    /// Whether `run` is one of these.
    pub fn is_for(&self, run: &Run) -> bool {
        let fits = |(pick, ware): (&Pick, &Ware)| pick.takes(*ware);
        (self.recipe, self.maker, self.picks.len(), self.plan)
            == (run.recipe, run.maker, run.fill.len(), run.plan)
            && self.picks.iter().zip(&run.fill).all(fits)
    }

    /// Whether the two differ in nothing but how many.
    pub(super) fn is_like(&self, other: &Self) -> bool {
        (self.recipe, &self.picks, self.maker, self.plan)
            == (other.recipe, &other.picks, other.maker, other.plan)
    }

    /// The next run, if there is all it takes. When not, the first slot there
    /// is too little for.
    pub fn next_run(
        &self,
        recipe: &FabRecipeDef,
        variants: &ItemVariants,
        owned: &Owned,
    ) -> Result<Run, usize> {
        let mut fill: Vec<Ware> = Vec::with_capacity(self.picks.len());
        for (i, (pick, slot)) in self.picks.iter().zip(&recipe.slots).enumerate() {
            let ware = pick.found(variants, owned, slot.count).ok_or(i)?;
            // The same thing in two slots has to do for both.
            let before = fill.iter().zip(&recipe.slots).filter(|(w, _)| **w == ware);
            let taken: u32 = before.map(|(_, s)| u32::from(s.count)).sum();
            if owned.of_ware(ware) < taken + u32::from(slot.count) {
                return Err(i);
            }
            fill.push(ware);
        }
        Ok(self.run_of(fill))
    }

    /// The next run, whether or not there is what it takes.
    pub(super) fn wished_run(&self) -> Run {
        let ware = |p: &Pick| match *p {
            Pick::Any(item) => item.into(),
            Pick::This(ware) => ware,
        };
        self.run_of(self.picks.iter().map(ware).collect())
    }

    fn run_of(&self, fill: Vec<Ware>) -> Run {
        Run {
            recipe: self.recipe,
            fill,
            maker: self.maker,
            plan: self.plan,
        }
    }

    /// Whether it can be, for loading a save.
    pub(super) fn is_valid(&self, defs: &Defs) -> bool {
        let Some(recipe) = defs.fabricator.recipe(self.recipe) else {
            return false;
        };
        let fits = |(p, slot): (&Pick, &RecipeSlot)| {
            let any = matches!(p, Pick::Any(_));
            defs.slot_refuses(slot, p.item()).is_none() && any != defs.slot_asks_which(slot)
        };
        self.picks.len() == recipe.slots.len()
            && self.runs > 0
            && self.picks.iter().zip(&recipe.slots).all(fits)
    }
}

/// So many of what a recipe makes to keep in stock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    pub recipe: u16,
    pub count: u16,
    /// For each slot the materials it may be made of, the first there is
    /// enough of. Never of any other; empty where it makes no difference.
    pub lists: Vec<Vec<u16>>,
    pub maker: Maker,
}

impl Kept {
    /// What an order for it is, with what there is `owned`; where there is
    /// nothing on a list, of the first on it.
    pub(super) fn order(&self, defs: &Defs, variants: &ItemVariants, owned: &Owned) -> Order {
        let slots = defs.fabricator.recipe(self.recipe).map(|r| &r.slots[..]);
        let slots = slots.unwrap_or(&[]).iter().zip(&self.lists);
        let picks = slots.map(|(slot, list)| match slot.exact() {
            Some(item) if list.is_empty() => Pick::Any(item),
            exact => {
                let of = |&kind: &u16| {
                    let all = owned.free_of(exact.unwrap_or(kind));
                    let its = all.filter(|&(w, n)| {
                        n >= u32::from(slot.count) && kind_in(defs, variants, w) == kind
                    });
                    its.max_by_key(|&(w, n)| (goodness(variants, w), n))
                };
                let found = list.iter().find_map(of).map(|(w, _)| w);
                let first = exact.or(list.first().copied()).unwrap_or(0);
                Pick::This(found.unwrap_or(first.into()))
            }
        });
        Order {
            recipe: self.recipe,
            runs: 1,
            picks: picks.collect(),
            maker: self.maker,
            plan: None,
        }
    }

    /// Whether it can be, for loading a save.
    pub(super) fn is_valid(&self, defs: &Defs) -> bool {
        let Some(recipe) = defs.fabricator.recipe(self.recipe) else {
            return false;
        };
        let fits = |(list, slot): (&Vec<u16>, &RecipeSlot)| {
            let kinds = listed_kinds(defs, slot);
            list.is_empty() == kinds.is_empty() && list.iter().all(|k| kinds.contains(k))
        };
        self.lists.len() == recipe.slots.len() && self.lists.iter().zip(&recipe.slots).all(fits)
    }
}

/// The materials that can be on the list of `slot`: those it takes, or that a
/// component it takes can be named for. A component nobody can say anything
/// of is listed as its own kind. None where it makes no difference.
pub fn listed_kinds(defs: &Defs, slot: &RecipeSlot) -> Vec<u16> {
    if !defs.slot_asks_which(slot) {
        return Vec::new();
    }
    match slot.exact() {
        None => defs.slot_kinds(slot),
        Some(item) => {
            let mut kinds = defs.component_materials(item);
            kinds.push(item);
            kinds
        }
    }
}

/// What `ware` is listed as ([`listed_kinds`]).
pub fn kind_in(defs: &Defs, variants: &ItemVariants, ware: Ware) -> u16 {
    ware.material(defs, variants).unwrap_or(ware.item)
}

/// How good `ware` is, to tell it from others of the same material.
pub fn goodness(variants: &ItemVariants, ware: Ware) -> u32 {
    let made = ware.variant.and_then(|id| variants.get(id));
    let stats = made.map_or(0, |r| r.stats.iter().map(|&(_, n)| u32::from(n)).sum());
    stats + u32::from(grade_of(variants, ware.variant))
}

/// Everyone who could make `recipe` at `at`: the player's own there, up and
/// skilled enough, the best first. Someone possessed too: what is given to
/// them waits for their hands.
pub fn makers(world: &World, grids: &Grids, at: Position, recipe: &FabRecipeDef) -> Vec<Entity> {
    let (skill, least) = recipe.min_skill;
    let sector = |at: &Position| grids.get(at.grid).map(|g| g.sector);
    let here = sector(&at);
    let able = people(world).filter(|who| {
        allegiance_of(world, who.id()).is_player()
            && who.get::<Position>().is_some_and(|p| sector(p) == here)
            && !is_downed(world, who.id())
            && skills::level(world, who.id(), skill) >= least
    });
    let mut able: Vec<Entity> = able.map(|e| e.id()).collect();
    let id = |who: &Entity| world.get::<PersistId>(*who).map(|p| p.0);
    able.sort_by_key(|who| {
        (
            std::cmp::Reverse(skills::level(world, *who, skill)),
            id(who),
        )
    });
    able
}

/// Whether `who` may make `recipe` at `at`, as `maker` has it.
pub(super) fn may_make(
    world: &World,
    grids: &Grids,
    (who, maker): (Entity, Maker),
    at: Position,
    recipe: &FabRecipeDef,
) -> bool {
    let (skill, least) = recipe.min_skill;
    let level = skills::level(world, who, skill);
    level >= least
        && match maker {
            Maker::Anyone => true,
            Maker::This(id) => by_id(world, id) == Some(who),
            Maker::Best => {
                let best = makers(world, grids, at, recipe);
                best.first()
                    .is_none_or(|&b| level >= skills::level(world, b, skill))
            }
        }
}

/// Whether there is somebody to make `recipe` at `at`, as `maker` has it.
pub fn has_maker(
    world: &World,
    grids: &Grids,
    maker: Maker,
    at: Position,
    recipe: &FabRecipeDef,
) -> bool {
    let all = makers(world, grids, at, recipe);
    match maker {
        Maker::This(id) => by_id(world, id).is_some_and(|who| all.contains(&who)),
        Maker::Best | Maker::Anyone => !all.is_empty(),
    }
}
