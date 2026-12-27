//! Fabricators make parts from materials, and stoves meals from crops, as
//! each is told to. Both work alike; only their recipes differ
//! ([`FabTab::maker`](crate::game::defs::FabTab::maker)).
//!
//! One ([`TileKind::is_fabricator`]) has a queue of [`Order`]s, each of a
//! recipe with what goes into its slots and who makes it, and for any recipe
//! a number to keep in stock ([`Kept`]). From those it settles on what to
//! make next ([`plan`]): the first queued there is all for, else what is kept
//! and has run short. What can't be made for now is passed over until it can.
//! From then until it is made it draws the recipe's power.
//!
//! While it has power, just what was chosen is brought to it, one slot at a
//! time ([`load`]), never anything in its place, and once all of it is in
//! someone who may ([`may_make`]) works at it ([`WorkingOn`] its tile) from
//! its front. Each tick of that
//! ([`fabricator_system`], after power) gets the run further by their pace;
//! at the end the materials are used up and what it makes is put down in
//! front, where crew tidy it away from. Without power whoever works at it
//! is let go, and it keeps what it holds.
//!
//! What is in it and no longer asked for comes back out in front; taken
//! down or broken, it leaves it on its tile. Crew do all this by themselves
//! ([`crate::game::jobs::JobKind::Fabricate`]). The recipes are in
//! `fabricator.ron`.

use std::collections::BTreeMap;

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::activity::other;
use crate::game::blueprint;
use crate::game::crafting::{self, ItemVariants, Ware};
use crate::game::defs::{Defs, FabRecipeDef, Work};
use crate::game::equipment::{carried, stock};
use crate::game::grid::Grids;
use crate::game::jobs::board::SUPPLY_LOOK_TICKS;
use crate::game::level::Level;
use crate::game::orders::take_commands;
use crate::game::schedule::{with_grids, TickCount};
use crate::game::skills;
use crate::game::systems::notify;
use crate::game::workplace::{faced, front, has_site, let_go, level_of, workers};
use crate::game::world::{Item, PlayerCommand, Position, TileKind, WorkingOn};

#[cfg(test)]
mod component_tests;
mod order;
mod orders;
mod owned;
mod status;
#[cfg(test)]
mod tests;

use order::may_make;
pub use order::{
    goodness, has_maker, kind_in, listed_kinds, makers, Kept, Maker, Order, Pick, Run,
};
pub use orders::{MOST_KEPT, MOST_RUNS};
pub use owned::{spoken_for, Owned};
pub use status::{status, Status};

/// What a fabricator is to make, and the run it is at. SAVE_VERSION 129+.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Fabricating {
    /// What is to be made, first to last.
    pub queue: Vec<Order>,
    /// What to keep in stock, by recipe.
    pub keep: Vec<Kept>,
    /// What it makes next, or is making.
    pub making: Option<Run>,
    /// How much of that is in each of its slots already; empty without any.
    pub loaded: Vec<u16>,
    /// The work done on it, in percent of a plain tick, summed.
    pub done: u32,
}

/// The fabricators of a level that have anything to do, by `(x, y)`.
pub type Fabricators = BTreeMap<(u16, u16), Fabricating>;

impl Fabricating {
    /// How much is in slot `i`.
    fn in_slot(&self, i: usize) -> u16 {
        self.loaded.get(i).copied().unwrap_or(0)
    }

    /// What its run of `recipe` still lacks: the first slot not full, what
    /// goes in and how many.
    pub fn missing(&self, recipe: &FabRecipeDef) -> Option<(usize, Ware, u16)> {
        let fill = &self.making.as_ref()?.fill;
        let mut slots = recipe.slots.iter().zip(fill).enumerate();
        slots.find_map(|(i, (slot, &ware))| {
            let short = slot.count - self.in_slot(i).min(slot.count);
            (short > 0).then_some((i, ware, short))
        })
    }

    /// What is in it: the thing and how many, for each slot with something.
    fn holds(&self) -> impl Iterator<Item = (Ware, u16)> + '_ {
        let fill = self.making.iter().flat_map(|run| run.fill.iter().copied());
        fill.zip(self.loaded.iter().copied()).filter(|h| h.1 > 0)
    }

    /// Everything it says it is to take, for checking a save.
    pub(crate) fn wares(&self) -> impl Iterator<Item = Ware> + '_ {
        let picks = self.queue.iter().flat_map(|o| o.picks.iter().copied());
        let picks = picks.filter_map(|p| match p {
            Pick::This(ware) => Some(ware),
            Pick::Any(_) => None,
        });
        picks.chain(self.making.iter().flat_map(|r| r.fill.iter().copied()))
    }

    /// Whether a fabricator can be at this at all, for loading a save.
    pub(crate) fn is_valid(&self, defs: &Defs) -> bool {
        let queued = |o: &Order| o.is_valid(defs) && o.runs <= MOST_RUNS;
        let kept = |k: &Kept| k.is_valid(defs) && (1..=MOST_KEPT).contains(&k.count);
        let begun = match self.making.as_ref() {
            None => self.loaded.is_empty() && self.done == 0,
            Some(run) => defs.fabricator.recipe(run.recipe).is_some_and(|recipe| {
                let slots = || recipe.slots.iter();
                let fits = slots()
                    .zip(&run.fill)
                    .all(|(slot, w)| defs.slot_refuses(slot, w.item).is_none());
                let room = slots().zip(&self.loaded).all(|(slot, &n)| n <= slot.count);
                let all_in = self.missing(recipe).is_none();
                fits && room
                    && run.fill.len() == recipe.slots.len()
                    && (self.loaded.is_empty() || self.loaded.len() == recipe.slots.len())
                    && self.done < recipe.work_ticks * 100
                    && (self.done == 0 || all_in)
            }),
        };
        self.queue.iter().all(queued)
            && self.keep.iter().all(kept)
            && self.keep.windows(2).all(|k| k[0].recipe < k[1].recipe)
            && begun
    }

    /// Whether nothing is asked of it and nothing is in it.
    fn is_idle(&self) -> bool {
        self.queue.is_empty() && self.keep.is_empty() && self.loaded.is_empty()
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
    Some((its, defs.fabricator.recipe(its.making.as_ref()?.recipe)?))
}

/// What the fabricators of `level` that have something to make draw, in
/// place of their tile's own draw.
pub fn draws(level: &Level, defs: &Defs) -> BTreeMap<(u16, u16), u32> {
    let making = level.fabricators.iter().filter_map(|(&at, its)| {
        let recipe = defs.fabricator.recipe(its.making.as_ref()?.recipe)?;
        Some((at, recipe.power_draw))
    });
    making.collect()
}

/// How many of the stack `item` the fabricator at `at` takes: what the first
/// slot for it lacks; none without power.
pub fn takes(world: &World, grids: &Grids, at: Position, item: Entity) -> u16 {
    slot_for(world, grids, at, item).map_or(0, |(_, count)| count)
}

/// The slot the stack `item` goes into at `at`, and how many of it.
fn slot_for(world: &World, grids: &Grids, at: Position, item: Entity) -> Option<(usize, u16)> {
    let stack = world.get::<Item>(item)?;
    let (its, recipe) = at_work(grids, world.resource::<Defs>(), at)?;
    let fill = &its.making.as_ref()?.fill;
    let mut slots = recipe.slots.iter().zip(fill).enumerate();
    slots.find_map(|(i, (slot, ware))| {
        let short = slot.count - its.in_slot(i).min(slot.count);
        let wanted = short > 0 && *ware == Ware::of(stack);
        wanted.then_some((i, short.min(stack.stack_count)))
    })
}

/// Whether the fabricator at `at` has power and all its run takes in it.
pub fn is_ready(grids: &Grids, defs: &Defs, at: Position) -> bool {
    at_work(grids, defs, at).is_some_and(|(its, recipe)| its.missing(recipe).is_none())
}

/// Whether `who` may work at what the fabricator at `at` makes: skilled
/// enough, and whom it was given to.
pub fn is_able(world: &World, grids: &Grids, who: Entity, at: Position) -> bool {
    let making = at_work(grids, world.resource::<Defs>(), at);
    making.is_some_and(|(its, recipe)| {
        let maker = its.making.as_ref().map_or(Maker::Anyone, |run| run.maker);
        may_make(world, grids, (who, maker), at, recipe)
    })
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
        notify(
            world,
            who,
            "This takes someone more skilled, or was given to another",
        );
    }
    true
}

/// `who` puts what the fabricator at `at` lacks of the stack `item` into
/// it. Whether anything went in.
fn load(world: &mut World, grids: &mut Grids, who: Entity, at: Position, item: Entity) -> bool {
    let Some((slot, count)) = slot_for(world, grids, at, item) else {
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
    let slots = its.making.as_ref().map_or(0, |run| run.fill.len());
    its.loaded.resize(slots, 0);
    its.loaded[slot] += put;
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
        let owned = plans.then(|| Owned::now(world, grids));
        for at in busy {
            fabricate(world, grids, at, owned.as_ref());
        }
    });
}

/// A tick of the fabricator at `at`; with what there is, `owned`, it may
/// settle on something else to make.
fn fabricate(world: &mut World, grids: &mut Grids, at: Position, owned: Option<&Owned>) {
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
    if owned.is_some() {
        its.queue.retain(|o| is_awaited(world, o));
    }
    if !wants(world, &its) {
        drop_run(world, level, at, &mut its);
    }
    if owned.is_some() && !its.is_idle() {
        // Another tile of the level may be asked who is about, so it is whole.
        level.fabricators.insert(at.xy(), its);
        let next = owned.and_then(|owned| settle(world, grids, at, owned));
        let Some(level) = grids.get_mut(at.grid).and_then(|g| g.level_mut(at.z)) else {
            return;
        };
        let Some(now) = level.fabricators.remove(&at.xy()) else {
            return;
        };
        its = now;
        if let Some(run) = next {
            drop_run(world, level, at, &mut its);
            its.making = Some(run);
        }
    }
    let Some(level) = grids.get_mut(at.grid).and_then(|g| g.level_mut(at.z)) else {
        return;
    };
    if work(world, level, at, &mut its) {
        finish(world, level, at, &mut its);
    }
    if !its.is_idle() {
        level.fabricators.insert(at.xy(), its);
    }
}

/// Whether the plan `order` is for still waits for it, if it is for one.
fn is_awaited(world: &World, order: &Order) -> bool {
    let recipe = world.resource::<Defs>().fabricator.recipe(order.recipe);
    let made = recipe.map_or(0, |r| r.output.0);
    (order.plan).is_none_or(|plan| blueprint::awaits(world, plan, made))
}

/// Whether what it is making is still asked for; true with nothing.
fn wants(world: &World, its: &Fabricating) -> bool {
    let Some(run) = &its.making else {
        return true;
    };
    let (defs, variants) = (world.resource::<Defs>(), world.resource::<ItemVariants>());
    let slots = defs.fabricator.recipe(run.recipe).map(|r| &r.slots[..]);
    let on_lists = |k: &Kept| {
        let mut all = run.fill.iter().zip(&k.lists).zip(slots.unwrap_or(&[]));
        all.all(|((&ware, list), slot)| {
            !defs.slot_asks_which(slot) || list.contains(&kind_in(defs, variants, ware))
        })
    };
    let same = |k: &Kept| (k.recipe, k.maker, None) == (run.recipe, run.maker, run.plan);
    let kept = |k: &Kept| same(k) && on_lists(k);
    its.queue.iter().any(|o| o.is_for(run)) || its.keep.iter().any(kept)
}

/// Let go of the run it is at, what is in it put down in front.
fn drop_run(world: &mut World, level: &Level, at: Position, its: &mut Fabricating) {
    give_back(world, front(level, at), its);
    if its.making.take().is_some() {
        let_go(world, at);
    }
}

/// What the fabricator at `at` turns to in place of what it is at, with what
/// there is `owned`; `None` to go on with that. It leaves a run it can't
/// finish for one it can, never one it can.
fn settle(world: &World, grids: &Grids, at: Position, owned: &Owned) -> Option<Run> {
    let its = level_of(grids, at)?.fabricators.get(&at.xy())?;
    let defs = world.resource::<Defs>();
    if let Some(run) = its.making.as_ref().filter(|_| !its.loaded.is_empty()) {
        let recipe = defs.fabricator.recipe(run.recipe)?;
        let mut all = owned.clone();
        its.holds().for_each(|(ware, n)| all.with(ware, n));
        let order = Order {
            recipe: run.recipe,
            runs: 1,
            picks: run.fill.iter().map(|&w| Pick::This(w)).collect(),
            maker: run.maker,
            plan: run.plan,
        };
        if can_make(world, grids, at, &order, recipe, &all).is_ok() {
            return None;
        }
        return plan(world, grids, at, its, owned).ok();
    }
    let next = plan(world, grids, at, its, owned).map_or_else(|first| first, Some);
    next.filter(|next| its.making.as_ref() != Some(next))
}

/// The next run of `order` at `at`, or what is in its way.
fn can_make(
    world: &World,
    grids: &Grids,
    at: Position,
    order: &Order,
    recipe: &FabRecipeDef,
    owned: &Owned,
) -> Result<Run, Stuck> {
    let run = order.next_run(recipe, world.resource(), owned);
    let run = run.map_err(Stuck::Slot)?;
    match has_maker(world, grids, order.maker, at, recipe) {
        true => Ok(run),
        false => Err(Stuck::NoMaker),
    }
}

/// Why something can't be made for now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stuck {
    /// There is too little for this slot.
    Slot(usize),
    /// Nobody there is to make it.
    NoMaker,
}

/// What is in the way of `order` at `at`, with what there is `owned`.
pub fn stuck(
    world: &World,
    grids: &Grids,
    at: Position,
    order: &Order,
    owned: &Owned,
) -> Option<Stuck> {
    let recipe = world.resource::<Defs>().fabricator.recipe(order.recipe)?;
    can_make(world, grids, at, order, recipe, owned).err()
}

/// What the fabricator at `at` told `its` orders makes next: the first
/// queued there is all for (what is `owned` counts, claimed or not), or, with
/// none in the queue that can be made, the first kept that has run short and
/// can. With nothing it can make, the first of them, as an error.
fn plan(
    world: &World,
    grids: &Grids,
    at: Position,
    its: &Fabricating,
    owned: &Owned,
) -> Result<Run, Option<Run>> {
    let (defs, variants) = (world.resource::<Defs>(), world.resource::<ItemVariants>());
    let short = |k: &&Kept| {
        let recipe = defs.fabricator.recipe(k.recipe);
        recipe.is_some_and(|r| owned.of(r.output.0) < u32::from(k.count))
    };
    let kept = its.keep.iter().filter(short);
    let kept = kept.map(|k| k.order(defs, variants, owned));
    let mut first = None;
    for order in its.queue.iter().cloned().chain(kept) {
        let Some(recipe) = defs.fabricator.recipe(order.recipe) else {
            continue;
        };
        if let Ok(run) = can_make(world, grids, at, &order, recipe, owned) {
            return Ok(run);
        }
        first.get_or_insert_with(|| order.wished_run());
    }
    Err(first)
}

/// Put what is in it down at `to`.
fn give_back(world: &mut World, to: Position, its: &mut Fabricating) {
    for (ware, count) in its.holds() {
        stock::pile_up_made(world, to, (ware.item, ware.variant), count);
    }
    its.loaded.clear();
    its.done = 0;
}

/// A tick of work at the fabricator at `at`. Whether its run is done.
fn work(world: &mut World, level: &Level, at: Position, its: &mut Fabricating) -> bool {
    // Being mended or taken down, it stands still: they work on that.
    if has_site(world, at) {
        return false;
    }
    let defs = world.resource::<Defs>();
    let making = its.making.as_ref();
    let recipe = making.and_then(|run| defs.fabricator.recipe(run.recipe));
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
/// down in front, as good as they and the best of those working at it were
/// ([`crafting::make`]).
fn finish(world: &mut World, level: &Level, at: Position, its: &mut Fabricating) {
    let Some(run) = its.making.take() else {
        return;
    };
    let defs = world.resource::<Defs>();
    let Some(recipe) = defs.fabricator.recipe(run.recipe) else {
        return;
    };
    let (made, skill, xp) = (recipe.output, recipe.min_skill.0, recipe.xp_reward);
    let crew = workers(world, at);
    let levels = crew.iter().map(|&who| skills::level(world, who, skill));
    let level_of_best = levels.max().unwrap_or(0);
    let variant = crafting::make(world, made.0, &run.fill, level_of_best);
    stock::pile_up_made(world, front(level, at), (made.0, variant), made.1);
    if let Some(plan) = run.plan {
        let item = made.0;
        blueprint::came(world, plan, Ware { item, variant });
    }
    if let Some(&who) = crew.first() {
        let one = Item {
            variant,
            ..world.resource::<Defs>().new_item(made.0, 1)
        };
        other::fabricated(world, who, one, made.1);
    }
    for who in crew {
        skills::learn(world, who, skill, xp);
        world.entity_mut(who).remove::<WorkingOn>();
    }
    its.loaded.clear();
    its.done = 0;
    its.ran(&run);
}
