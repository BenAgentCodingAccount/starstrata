//! What there is to make things from.

use std::collections::{BTreeMap, HashMap};

use bevy_ecs::world::World;

use super::{Fabricating, Pick};
use crate::game::crafting::Ware;
use crate::game::defs::Defs;
use crate::game::grid::Grids;
use crate::game::view::owned_wares;

/// What the player owns to make things from, and of what is made.
#[derive(Debug, Clone, Default)]
pub struct Owned {
    wares: BTreeMap<Ware, u32>,
    kinds: HashMap<u16, u32>,
    /// What of it is for building with.
    building: BTreeMap<Ware, u32>,
}

impl Owned {
    pub fn now(world: &World, grids: &Grids) -> Self {
        let wares = owned_wares(world, grids);
        let mut kinds = HashMap::new();
        for (ware, n) in &wares {
            *kinds.entry(ware.item).or_default() += n;
        }
        let building = crate::game::blueprint::spoken_for(world);
        Self {
            wares,
            kinds,
            building,
        }
    }

    /// How many of item kind `item` there are.
    pub fn of(&self, item: u16) -> u32 {
        self.kinds.get(&item).copied().unwrap_or(0)
    }

    /// How many of just `ware` there are.
    pub fn of_ware(&self, ware: Ware) -> u32 {
        self.wares.get(&ware).copied().unwrap_or(0)
    }

    /// All there is.
    pub fn wares(&self) -> impl Iterator<Item = (Ware, u32)> + '_ {
        self.wares.iter().map(|(&w, &n)| (w, n))
    }

    /// Each different `item` there is, and how many of it.
    pub fn wares_of(&self, item: u16) -> impl Iterator<Item = (Ware, u32)> + '_ {
        let all = self.wares.range(Ware::from(item)..);
        all.take_while(move |(w, _)| w.item == item)
            .map(|(&w, &n)| (w, n))
    }

    /// [`Self::wares_of`], less what is set aside for building with.
    pub fn free_of(&self, item: u16) -> impl Iterator<Item = (Ware, u32)> + '_ {
        let left = |(w, n): (Ware, u32)| {
            let kept = self.building.get(&w).copied().unwrap_or(0);
            (w, n.saturating_sub(kept))
        };
        self.wares_of(item).map(left)
    }

    /// What is for building with.
    pub fn building(&self) -> &BTreeMap<Ware, u32> {
        &self.building
    }

    /// With `count` of `ware` more, that is in something already.
    pub(super) fn with(&mut self, ware: Ware, count: u16) {
        *self.wares.entry(ware).or_default() += u32::from(count);
        *self.kinds.entry(ware.item).or_default() += u32::from(count);
    }
}

/// How many of each thing the queue of `its` is still to take of just that.
pub fn spoken_for(defs: &Defs, its: &Fabricating) -> BTreeMap<Ware, u32> {
    let mut all: BTreeMap<Ware, u32> = BTreeMap::new();
    for order in &its.queue {
        let Some(recipe) = defs.fabricator.recipe(order.recipe) else {
            continue;
        };
        for (pick, slot) in order.picks.iter().zip(&recipe.slots) {
            if let Pick::This(ware) = *pick {
                *all.entry(ware).or_default() += u32::from(order.runs) * u32::from(slot.count);
            }
        }
    }
    let run = its.making.iter().flat_map(|run| run.fill.iter());
    for (ware, &loaded) in run.zip(&its.loaded) {
        if let Some(n) = all.get_mut(ware) {
            *n = n.saturating_sub(loaded.into());
        }
    }
    all
}
