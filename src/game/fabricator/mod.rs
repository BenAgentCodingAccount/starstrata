//! Fabricators make parts from materials, and stoves meals from crops, as
//! each is told to. Both work alike; only their recipes differ
//! ([`FabTab::maker`](crate::game::defs::FabTab::maker)).
//!
//! One ([`TileKind::is_fabricator`]) has a queue of recipes with how
//! many runs of each, and for any recipe a number to keep in stock
//! ([`orders`]). From those it settles on what to make next ([`plan`]):
//! the first queued whose materials there are, else what is kept and has
//! run short. From then until it is made it draws the recipe's power.
//!
//! While it has power, exactly what one run takes is brought to it, one
//! kind at a time ([`load`]), and once all of it is in someone works at it
//! ([`WorkingOn`] its tile) from its front. Each tick of that
//! ([`fabricator_system`], after power) gets the run further by their pace;
//! at the end the materials are used up and what it makes is put down in
//! front, where crew tidy it away from. Without power whoever works at it
//! is let go, and it keeps what it holds.
//!
//! What is in it and no longer asked for comes back out in front; taken
//! down or broken, it leaves it on its tile. Crew do all this by themselves
//! ([`crate::game::jobs::JobKind::Fabricate`]). The recipes are in
//! `fabricator.ron`.

use std::collections::{BTreeMap, HashMap};

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::activity::other;
use crate::game::defs::{Defs, FabRecipeDef, FabricatorDef, Work};
use crate::game::equipment::{carried, stock};
use crate::game::grid::Grids;
use crate::game::jobs::board::SUPPLY_LOOK_TICKS;
use crate::game::level::Level;
use crate::game::orders::take_commands;
use crate::game::schedule::{with_grids, TickCount};
use crate::game::skills;
use crate::game::systems::notify;
use crate::game::view::owned_counts;
use crate::game::workplace::{faced, front, has_site, let_go, level_of, workers};
use crate::game::world::{Item, PlayerCommand, Position, TileKind, WorkingOn};

mod orders;
mod status;
#[cfg(test)]
mod tests;

pub use orders::{MOST_KEPT, MOST_RUNS};
pub use status::{status, Status};

/// What a fabricator is to make, and the run it is at.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Fabricating {
    /// Recipes and how many runs of each, first to last.
    pub queue: Vec<(u16, u16)>,
    /// How many of what a recipe makes to keep in stock, by recipe.
    pub keep: BTreeMap<u16, u16>,
    /// The recipe it makes next, or is making.
    pub making: Option<u16>,
    /// What of it is in already: `(item kind, count)`, each kind once.
    pub loaded: Vec<(u16, u16)>,
    /// The work done on it, in percent of a plain tick, summed.
    pub done: u32,
}

/// The fabricators of a level that have anything to do, by `(x, y)`.
pub type Fabricators = BTreeMap<(u16, u16), Fabricating>;

impl Fabricating {
    /// What `recipe` still lacks: its first input that is not all in.
    pub fn missing(&self, recipe: &FabRecipeDef) -> Option<(u16, u16)> {
        recipe.inputs.iter().find_map(|&(item, count)| {
            let short = count - self.has(item).min(count);
            (short > 0).then_some((item, short))
        })
    }

    /// How many of `item` are in.
    fn has(&self, item: u16) -> u16 {
        let found = self.loaded.iter().find(|&&(kind, _)| kind == item);
        found.map_or(0, |&(_, count)| count)
    }

    /// Whether recipe `id` is asked for.
    fn wants(&self, id: u16) -> bool {
        self.keep.contains_key(&id) || self.queue.iter().any(|&(q, _)| q == id)
    }

    /// Whether a fabricator can be at this at all, for loading a save.
    pub(crate) fn is_valid(&self, def: &FabricatorDef) -> bool {
        let known = |id: u16| def.recipe(id).is_some();
        let queued = |&(id, runs): &(u16, u16)| {
            let once = self.queue.iter().filter(|q| q.0 == id).count() == 1;
            known(id) && once && (1..=MOST_RUNS).contains(&runs)
        };
        let kept = |(&id, &n): (&u16, &u16)| known(id) && (1..=MOST_KEPT).contains(&n);
        let begun = match self.making.map(|id| def.recipe(id)) {
            None => self.loaded.is_empty() && self.done == 0,
            Some(None) => false,
            Some(Some(recipe)) => {
                let fits = |&(kind, n): &(u16, u16)| {
                    let once = self.loaded.iter().filter(|l| l.0 == kind).count() == 1;
                    once && n > 0 && recipe.inputs.iter().any(|&(k, all)| k == kind && n <= all)
                };
                let all_in = self.missing(recipe).is_none();
                self.loaded.iter().all(fits)
                    && self.done < recipe.work_ticks * 100
                    && (self.done == 0 || all_in)
            }
        };
        self.queue.iter().all(queued) && self.keep.iter().all(kept) && begun
    }

    /// Whether nothing is asked of it and nothing is in it.
    fn is_idle(&self) -> bool {
        *self == Self::default()
    }
}

/// Whether the fabricator at `(x, y)` of `level` has power; false where
/// there is none.
pub fn runs(level: &Level, (x, y): (u16, u16)) -> bool {
    let kind = level.tile_map.tile(x, y);
    kind.is_some_and(TileKind::is_fabricator) && level.power.powered.binary_search(&(x, y)).is_ok()
}

/// What the fabricator at `at` makes, if it has power and something to
/// make.
pub fn at_work<'a>(
    grids: &'a Grids,
    defs: &'a Defs,
    at: Position,
) -> Option<(&'a Fabricating, &'a FabRecipeDef)> {
    let level = level_of(grids, at).filter(|l| runs(l, at.xy()))?;
    let its = level.fabricators.get(&at.xy())?;
    Some((its, defs.fabricator.recipe(its.making?)?))
}

/// What the fabricators of `level` that have something to make draw, in
/// place of their tile's own draw.
pub fn draws(level: &Level, defs: &Defs) -> BTreeMap<(u16, u16), u32> {
    let making = level.fabricators.iter().filter_map(|(&at, its)| {
        let recipe = defs.fabricator.recipe(its.making?)?;
        Some((at, recipe.power_draw))
    });
    making.collect()
}

/// How many of the stack `item` the fabricator at `at` takes: what the run
/// lacks of it; none without power.
pub fn takes(world: &World, grids: &Grids, at: Position, item: Entity) -> u16 {
    let Some(stack) = world.get::<Item>(item) else {
        return 0;
    };
    let Some((its, recipe)) = at_work(grids, world.resource::<Defs>(), at) else {
        return 0;
    };
    let mut inputs = recipe.inputs.iter();
    let wanted = inputs.find(|&&(kind, _)| kind == stack.item_type_id);
    wanted.map_or(0, |&(kind, count)| {
        let short = count - its.has(kind).min(count);
        short.min(stack.stack_count)
    })
}

/// Whether the fabricator at `at` has power and all its run takes in it.
pub fn is_ready(grids: &Grids, defs: &Defs, at: Position) -> bool {
    at_work(grids, defs, at).is_some_and(|(its, recipe)| its.missing(recipe).is_none())
}

/// Whether `who` is skilled enough for what the fabricator at `at` makes.
pub fn is_able(world: &World, grids: &Grids, who: Entity, at: Position) -> bool {
    let making = at_work(grids, world.resource::<Defs>(), at);
    making.is_some_and(|(_, r)| skills::level(world, who, r.min_skill.0) >= r.min_skill.1)
}

/// The fabricator or stove `who` faces from its front.
pub fn faced_maker(world: &World, grids: &Grids, who: Entity) -> Option<Position> {
    let kinds = [TileKind::Fabricator, TileKind::Stove];
    kinds.into_iter().find_map(|k| faced(world, grids, who, k))
}

/// `who` sees to the fabricator they face: puts in what the run lacks of
/// the stack `item` they carry, and works at it if all is in and they are
/// skilled enough. Whether there was anything to do.
pub fn tend(world: &mut World, grids: &mut Grids, who: Entity, item: Option<Entity>) -> bool {
    let Some(at) = faced_maker(world, grids, who).filter(|&at| !has_site(world, at)) else {
        return false;
    };
    let loaded = item.is_some_and(|item| load(world, grids, who, at, item));
    if !is_ready(grids, world.resource::<Defs>(), at) {
        return loaded;
    }
    if is_able(world, grids, who, at) {
        world.entity_mut(who).insert(WorkingOn(at));
    } else {
        notify(world, who, "It takes more skill than you have");
    }
    true
}

/// `who` puts what the fabricator at `at` lacks of the stack `item` into
/// it. Whether anything went in.
fn load(world: &mut World, grids: &mut Grids, who: Entity, at: Position, item: Entity) -> bool {
    let count = takes(world, grids, at, item);
    let Some(kind) = world.get::<Item>(item).map(|i| i.item_type_id) else {
        return false;
    };
    let mut put = 0;
    while put < count && stock::use_one(world, who, item).is_ok() {
        put += 1;
    }
    let level = grids.get_mut(at.grid).and_then(|g| g.level_mut(at.z));
    let its = level.and_then(|l| l.fabricators.get_mut(&at.xy()));
    let (Some(its), true) = (its, put > 0) else {
        return false;
    };
    match its.loaded.iter_mut().find(|(k, _)| *k == kind) {
        Some((_, has)) => *has += put,
        None => its.loaded.push((kind, put)),
    }
    true
}

/// Carries out [`PlayerCommand::Fabricate`]. Runs with the other uses of
/// what is ahead, before anyone's work.
pub fn tend_system(world: &mut World) {
    let orders = take_commands(world, |c| matches!(c, PlayerCommand::Fabricate { .. }));
    for order in orders {
        let PlayerCommand::Fabricate { item } = order.command else {
            continue;
        };
        let who = order.actor;
        let stack = item.and_then(|id| carried::find_by_id(world, who, id));
        with_grids(world, |world, grids| {
            tend(world, grids, who, stack.map(|c| c.item));
        });
    }
}

/// A tick of every fabricator with anything to do, by grid, level and tile.
pub fn fabricator_system(world: &mut World) {
    with_grids(world, |world, grids| {
        let mut busy: Vec<Position> = Vec::new();
        for grid in grids.iter() {
            for (z, level) in grid.levels.iter() {
                let tiles = level.fabricators.keys();
                busy.extend(tiles.map(|&(x, y)| Position::new(grid.id, x, y, z)));
            }
        }
        if busy.is_empty() {
            return;
        }
        let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
        let plans = tick.is_multiple_of(SUPPLY_LOOK_TICKS);
        // What there is to make things from, counted once for all of them.
        let owned = plans.then(|| owned_counts(world, grids));
        for at in busy {
            fabricate(world, grids, at, owned.as_ref());
        }
    });
}

/// A tick of the fabricator at `at`; with what there is, `owned`, it may
/// settle on something else to make.
fn fabricate(
    world: &mut World,
    grids: &mut Grids,
    at: Position,
    owned: Option<&HashMap<u16, u32>>,
) {
    let Some(level) = grids.get_mut(at.grid).and_then(|g| g.level_mut(at.z)) else {
        return;
    };
    let Some(mut its) = level.fabricators.remove(&at.xy()) else {
        return;
    };
    let kind = level.tile_map.tile(at.x, at.y);
    if !kind.is_some_and(TileKind::is_fabricator) {
        give_back(world, at, &mut its);
        return;
    }
    if its.making.is_some_and(|id| !its.wants(id)) {
        let ahead = front(level, at);
        give_back(world, ahead, &mut its);
        its.making = None;
        let_go(world, at);
    }
    if let Some(owned) = owned.filter(|_| its.loaded.is_empty()) {
        its.making = plan(world.resource::<Defs>(), &its, owned);
    }
    if work(world, level, at, &mut its) {
        finish(world, level, at, &mut its);
    }
    if !its.is_idle() {
        level.fabricators.insert(at.xy(), its);
    }
}

/// What a fabricator told `its` orders makes next: the first queued recipe
/// there are the materials for (what is `owned` counts, claimed or not),
/// or, with none in the queue, the first kept one that has run short and
/// there are the materials for. With materials for none of them, the first.
fn plan(defs: &Defs, its: &Fabricating, owned: &HashMap<u16, u32>) -> Option<u16> {
    let have = |item: u16| owned.get(&item).copied().unwrap_or(0);
    let short = |(&id, &target): (&u16, &u16)| {
        let made = defs.fabricator.recipe(id)?.output.0;
        (have(made) < u32::from(target)).then_some(id)
    };
    let mut asked: Vec<u16> = its.queue.iter().map(|&(id, _)| id).collect();
    if asked.is_empty() {
        asked.extend(its.keep.iter().filter_map(short));
    }
    let can = |id: &&u16| {
        let recipe = defs.fabricator.recipe(**id);
        recipe.is_some_and(|r| r.inputs.iter().all(|&(i, n)| have(i) >= u32::from(n)))
    };
    asked.iter().find(can).or(asked.first()).copied()
}

/// Put what is in it down at `to`.
fn give_back(world: &mut World, to: Position, its: &mut Fabricating) {
    for (kind, count) in std::mem::take(&mut its.loaded) {
        stock::pile_up(world, to, kind, count);
    }
    its.done = 0;
}

/// A tick of work at the fabricator at `at`. Whether its run is done.
fn work(world: &mut World, level: &Level, at: Position, its: &mut Fabricating) -> bool {
    // Being mended or taken down, it stands still: they work on that.
    if has_site(world, at) {
        return false;
    }
    let defs = world.resource::<Defs>();
    let recipe = its.making.and_then(|id| defs.fabricator.recipe(id));
    let ready = recipe.filter(|r| runs(level, at.xy()) && its.missing(r).is_none());
    let Some((skill, all)) = ready.map(|r| (r.min_skill.0, r.work_ticks * 100)) else {
        let_go(world, at);
        return false;
    };
    for who in workers(world, at) {
        its.done += skills::rate_by(world, who, Work::Fabricate, skill);
    }
    its.done >= all
}

/// The run is done: the materials are used up, and what it makes is put
/// down in front.
fn finish(world: &mut World, level: &Level, at: Position, its: &mut Fabricating) {
    let defs = world.resource::<Defs>();
    let Some(recipe) = its.making.and_then(|id| defs.fabricator.recipe(id)) else {
        return;
    };
    let (id, made, skill, xp) = (
        recipe.id,
        recipe.output,
        recipe.min_skill.0,
        recipe.xp_reward,
    );
    stock::pile_up(world, front(level, at), made.0, made.1);
    let crew = workers(world, at);
    if let Some(&who) = crew.first() {
        other::fabricated(world, who, made.0, made.1);
    }
    for who in crew {
        skills::learn(world, who, skill, xp);
        world.entity_mut(who).remove::<WorkingOn>();
    }
    its.loaded.clear();
    its.done = 0;
    its.making = None;
    its.ran(id);
}
